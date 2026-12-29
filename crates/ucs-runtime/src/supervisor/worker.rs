use std::time::Instant;

use tokio::sync::watch;

use crate::{
    connection::{ConnectionState, PluginConnectionService},
    events::EventBus,
    manifest::LoadedPlugin,
    security::PluginApproval,
};

use super::{
    PluginProcess, PluginStatus, ProcessState, SupervisorConfig,
    backoff::{STABLE_UPTIME, restart_delay, should_restart},
};

pub(crate) struct PluginWorker {
    pub plugin: LoadedPlugin,
    pub approval: PluginApproval,
    pub config: SupervisorConfig,
    pub event_bus: EventBus,
    pub status: watch::Sender<PluginStatus>,

    pub stop: watch::Receiver<bool>,

    pub connection: watch::Sender<Option<PluginConnectionService>>,
}

impl PluginWorker {
    fn publish(&self, state: ProcessState, pid: Option<u32>, attempts: u32, error: Option<String>) {
        self.status.send_replace(PluginStatus {
            plugin_id: self.plugin.manifest.plugin.id.clone(),

            state,

            pid,

            restart_attempts: attempts,

            last_error: error,
        });
    }
}

async fn wait_for_stop(stop: &mut watch::Receiver<bool>) {
    loop {
        if *stop.borrow_and_update() {
            return;
        }

        if stop.changed().await.is_err() {
            return;
        }
    }
}

enum RunOutcome {
    Stopped,

    Exited { failed: bool },

    ConnectionLost,

    ProcessError,
}

async fn monitor_process(
    process: &mut PluginProcess,
    stop: &mut watch::Receiver<bool>,
) -> RunOutcome {
    let mut connection = process.connection().subscribe_state();

    tokio::select! {
        biased;

        _ = wait_for_stop(stop) => {
            RunOutcome::Stopped
        }

        result = process.wait() => {
            match result {
                Ok(status) => RunOutcome::Exited {
                    failed: !status.success(),
                },

                Err(_) => RunOutcome::ProcessError,
            }
        }

        _ = async {
            loop {
                let state = *connection.borrow();

                if state != ConnectionState::Ready {
                    return;
                }

                if connection.changed().await.is_err() {
                    return;
                }
            }
        } => {
            RunOutcome::ConnectionLost
        }
    }
}

impl PluginWorker {
    pub async fn run(mut self) {
        let mut attempts = 0_u32;

        loop {
            if *self.stop.borrow() {
                break;
            }

            self.publish(ProcessState::Starting, None, attempts, None);

            let startup = tokio::select! {
                biased;

                _ = wait_for_stop(&mut self.stop) => {
                    break;
                }

                result = PluginProcess::spawn(
                    &self.plugin,
                    &self.approval,
                    self.config.clone(),
                    self.event_bus.clone(),
                ) => result,
            };

            let (failed, error) = match startup {
                Ok(mut process) => {
                    let started_at = Instant::now();

                    self.connection
                        .send_replace(Some(process.connection().clone()));

                    self.publish(ProcessState::Running, process.pid(), attempts, None);

                    let outcome = monitor_process(&mut process, &mut self.stop).await;

                    self.connection.send_replace(None);

                    if started_at.elapsed() >= STABLE_UPTIME {
                        attempts = 0;
                    }

                    match outcome {
                        RunOutcome::Stopped => {
                            self.publish(ProcessState::Stopping, process.pid(), attempts, None);

                            if process.shutdown().await.is_err() {
                                let _ = process.terminate().await;
                            }

                            break;
                        }

                        RunOutcome::Exited { failed } => {
                            let _ = process.terminate().await;

                            let error =
                                failed.then(|| "Plugin process exited unsuccessfully".to_owned());

                            (failed, error)
                        }

                        RunOutcome::ConnectionLost => {
                            // The process may have exited normally
                            // just before its IPC stream closed.
                            let failed = match process.try_wait() {
                                Ok(Some(status)) => !status.success(),

                                _ => true,
                            };

                            let _ = process.terminate().await;

                            let error = failed.then(|| "Plugin connection lost".to_owned());

                            (failed, error)
                        }

                        RunOutcome::ProcessError => {
                            let _ = process.terminate().await;

                            (true, Some("Plugin process monitoring failed".into()))
                        }
                    }
                }

                Err(error) => {
                    tracing::error!(
                        plugin_id = %self.plugin.manifest.plugin.id,
                        error = %error,
                        "Plugin startup failed"
                    );
                    (true, Some(format!("Plugin startup failed: {error}")))
                }
            };

            if *self.stop.borrow() {
                break;
            }

            let restart = &self.plugin.manifest.restart;

            if !should_restart(restart.policy, failed) || attempts >= restart.max_attempts {
                self.publish(
                    if failed {
                        ProcessState::Failed
                    } else {
                        ProcessState::Stopped
                    },
                    None,
                    attempts,
                    error,
                );

                return;
            }

            attempts += 1;

            let delay = restart_delay(restart, attempts);

            self.publish(ProcessState::Backoff, None, attempts, error);

            tokio::select! {
                biased;

                _ = wait_for_stop(&mut self.stop) => {
                    break;
                }

                _ = tokio::time::sleep(delay) => {}
            }
        }

        self.connection.send_replace(None);

        self.publish(ProcessState::Stopped, None, attempts, None);
    }
}
