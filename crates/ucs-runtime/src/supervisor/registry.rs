use std::collections::HashMap;

use tokio::{sync::watch, task::JoinHandle};

use crate::{
    RuntimeError, RuntimeResult,
    connection::PluginConnectionService,
    events::{EventBus, RuntimeEvent},
    manifest::LoadedPlugin,
    security::PluginApproval,
};

use super::{PluginStatus, SupervisorConfig, worker::PluginWorker};

struct WorkerHandle {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

struct RegisteredPlugin {
    plugin: LoadedPlugin,
    approval: PluginApproval,
    status: watch::Sender<PluginStatus>,
    connection: watch::Sender<Option<PluginConnectionService>>,
    worker: Option<WorkerHandle>,
}

pub struct PluginSupervisor {
    config: SupervisorConfig,
    event_bus: EventBus,
    plugins: HashMap<String, RegisteredPlugin>,
}

impl PluginSupervisor {
    pub fn new(config: SupervisorConfig) -> Self {
        Self {
            config,
            event_bus: EventBus::default(),
            plugins: HashMap::new(),
        }
    }

    pub fn subscribe_events(&self) -> tokio::sync::broadcast::Receiver<RuntimeEvent> {
        self.event_bus.subscribe()
    }

    pub fn register(
        &mut self,
        plugin: LoadedPlugin,
        approval: PluginApproval,
    ) -> RuntimeResult<()> {
        approval.validate(&plugin.manifest)?;

        let id = plugin.manifest.plugin.id.clone();

        if self.plugins.contains_key(&id) {
            return Err(RuntimeError::PluginAlreadyRegistered);
        }

        let (status, _) = watch::channel(PluginStatus::new(&id));

        let (connection, _) = watch::channel(None);

        self.plugins.insert(
            id,
            RegisteredPlugin {
                plugin,

                approval,

                status,

                connection,

                worker: None,
            },
        );

        Ok(())
    }
    pub async fn start(&mut self, plugin_id: &str) -> RuntimeResult<()> {
        let entry = self
            .plugins
            .get_mut(plugin_id)
            .ok_or(RuntimeError::PluginNotRegistered)?;

        if let Some(worker) = &entry.worker
            && !worker.task.is_finished()
        {
            return Err(RuntimeError::PluginAlreadyRunning);
        }

        if let Some(worker) = entry.worker.take() {
            worker
                .task
                .await
                .map_err(|_| RuntimeError::PluginWorkerFailed)?;
        }

        let (stop, stop_rx) = watch::channel(false);

        let mut status = PluginStatus::new(plugin_id);

        status.state = super::ProcessState::Starting;

        entry.status.send_replace(status);

        entry.connection.send_replace(None);

        let worker = PluginWorker {
            plugin: entry.plugin.clone(),
            approval: entry.approval.clone(),
            config: self.config.clone(),
            event_bus: self.event_bus.clone(),
            status: entry.status.clone(),

            stop: stop_rx,

            connection: entry.connection.clone(),
        };

        let task = tokio::spawn(worker.run());

        entry.worker = Some(WorkerHandle { stop, task });

        Ok(())
    }
    pub async fn stop(&mut self, plugin_id: &str) -> RuntimeResult<()> {
        let entry = self
            .plugins
            .get_mut(plugin_id)
            .ok_or(RuntimeError::PluginNotRegistered)?;

        if let Some(worker) = &mut entry.worker {
            worker.stop.send_replace(true);

            let result = (&mut worker.task).await;

            entry.worker.take();

            entry.connection.send_replace(None);

            entry.status.send_replace(PluginStatus::new(plugin_id));

            result.map_err(|_| RuntimeError::PluginWorkerFailed)?;
        } else {
            entry.connection.send_replace(None);

            entry.status.send_replace(PluginStatus::new(plugin_id));
        }

        Ok(())
    }

    pub async fn restart(&mut self, plugin_id: &str) -> RuntimeResult<()> {
        self.stop(plugin_id).await?;

        self.start(plugin_id).await
    }

    pub async fn unregister(&mut self, plugin_id: &str) -> RuntimeResult<()> {
        self.stop(plugin_id).await?;

        self.plugins.remove(plugin_id);

        Ok(())
    }
    pub fn status(&self, plugin_id: &str) -> RuntimeResult<PluginStatus> {
        let entry = self
            .plugins
            .get(plugin_id)
            .ok_or(RuntimeError::PluginNotRegistered)?;

        Ok(entry.status.borrow().clone())
    }

    pub fn subscribe_status(
        &self,
        plugin_id: &str,
    ) -> RuntimeResult<watch::Receiver<PluginStatus>> {
        let entry = self
            .plugins
            .get(plugin_id)
            .ok_or(RuntimeError::PluginNotRegistered)?;

        Ok(entry.status.subscribe())
    }

    pub fn list(&self) -> Vec<PluginStatus> {
        let mut plugins: Vec<_> = self
            .plugins
            .values()
            .map(|entry| entry.status.borrow().clone())
            .collect();

        plugins.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id));

        plugins
    }
    pub fn subscribe_connection(
        &self,
        plugin_id: &str,
    ) -> RuntimeResult<watch::Receiver<Option<PluginConnectionService>>> {
        let entry = self
            .plugins
            .get(plugin_id)
            .ok_or(RuntimeError::PluginNotRegistered)?;

        Ok(entry.connection.subscribe())
    }

    pub fn connection(&self, plugin_id: &str) -> RuntimeResult<PluginConnectionService> {
        let entry = self
            .plugins
            .get(plugin_id)
            .ok_or(RuntimeError::PluginNotRegistered)?;

        entry
            .connection
            .borrow()
            .clone()
            .ok_or(RuntimeError::NotReady)
    }
    pub async fn shutdown_all(&mut self) -> RuntimeResult<()> {
        for entry in self.plugins.values() {
            if let Some(worker) = &entry.worker {
                worker.stop.send_replace(true);
            }
        }

        let ids: Vec<_> = self.plugins.keys().cloned().collect();

        let mut first_error = None;

        for id in ids {
            if let Err(error) = self.stop(&id).await
                && first_error.is_none()
            {
                first_error = Some(error);
            }
        }

        match first_error {
            Some(error) => Err(error),

            None => Ok(()),
        }
    }
}

impl Drop for PluginSupervisor {
    fn drop(&mut self) {
        for entry in self.plugins.values() {
            if let Some(worker) = &entry.worker {
                worker.stop.send_replace(true);
            }
        }
    }
}
