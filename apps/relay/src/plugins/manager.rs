use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result, bail, ensure};

use tempfile::TempDir;

use ucs_models::Capability;

use ucs_plugin_protocol::v1::{HealthRequest, host_command::Command, plugin_response::Response};
use ucs_protocol::personal::{PluginState, PluginSummary};

use ucs_runtime::{
    connection::PluginConnectionService,
    events::RuntimeEvent,
    manifest::load_plugin,
    security::PluginApproval,
    supervisor::{PluginSupervisor, ProcessState, SupervisorConfig},
};

use super::config::PluginConfig;

const ECHO_PLUGIN_ID: &str = "org.ucs.echo";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
struct PluginMetadata {
    name: String,
    version: String,
}

pub struct PluginManager {
    supervisor: PluginSupervisor,

    metadata: HashMap<String, PluginMetadata>,

    _runtime_directory: TempDir,
}

impl PluginManager {
    pub fn new(config: PluginConfig) -> Result<Self> {
        let runtime_directory = tempfile::Builder::new()
            .prefix("ucs-relay-")
            .tempdir_in("/tmp")
            .context("Unable to create plugin runtime directory")?;

        let supervisor_config = SupervisorConfig::new(
            runtime_directory.path().join("runtime"),
            config.data_directory,
        );

        let mut supervisor = PluginSupervisor::new(supervisor_config);

        let plugin = load_plugin(&config.package_directory)?;

        ensure!(
            plugin.manifest.plugin.id == ECHO_PLUGIN_ID,
            "Only the trusted Echo plugin is supported \
             by this development configuration"
        );

        let plugin_id = plugin.manifest.plugin.id.clone();

        let metadata = PluginMetadata {
            name: plugin.manifest.plugin.name.clone(),

            version: plugin.manifest.plugin.version.clone(),
        };

        let mut approval = PluginApproval::denied(&plugin.manifest);

        approval.capabilities.extend([
            Capability::SendText,
            Capability::ReceiveText,
            Capability::ListConversations,
        ]);

        supervisor.register(plugin, approval)?;

        let metadata = HashMap::from([(plugin_id, metadata)]);

        Ok(Self {
            supervisor,
            metadata,
            _runtime_directory: runtime_directory,
        })
    }

    pub async fn start_all(&mut self) -> Result<()> {
        let plugin_ids: Vec<String> = self.metadata.keys().cloned().collect();

        for plugin_id in plugin_ids {
            tracing::info!(
                plugin_id = %plugin_id,
                "Starting plugin"
            );

            if let Err(error) = self.start_plugin(&plugin_id).await {
                if let Err(cleanup_error) = self.shutdown().await {
                    tracing::error!(
                        error = %cleanup_error,
                        "Plugin startup cleanup failed"
                    );
                }

                return Err(error);
            }
        }

        Ok(())
    }

    async fn start_plugin(&mut self, plugin_id: &str) -> Result<()> {
        self.supervisor.start(plugin_id).await?;

        let mut status = self.supervisor.subscribe_status(plugin_id)?;

        tokio::time::timeout(STARTUP_TIMEOUT, async {
            loop {
                let current = status.borrow_and_update().clone();

                match current.state {
                    ProcessState::Running => {
                        tracing::info!(
                            plugin_id = %plugin_id,
                            pid = ?current.pid,
                            "Plugin ready"
                        );

                        return Ok(());
                    }

                    ProcessState::Failed => {
                        bail!("Plugin {} failed: {:?}", plugin_id, current.last_error,);
                    }

                    ProcessState::Stopped => {
                        bail!("Plugin {} stopped during startup", plugin_id,);
                    }

                    _ => {}
                }

                status.changed().await?;
            }
        })
        .await
        .context("Plugin startup timed out")?
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        tracing::info!("Shutting down plugin runtime");

        self.supervisor.shutdown_all().await?;

        tracing::info!("Plugin runtime stopped");

        Ok(())
    }

    pub fn accepts_event(&self, event: &RuntimeEvent) -> bool {
        self.supervisor
            .connection(&event.plugin_id)
            .is_ok_and(|connection| connection.accepts_events_from(event.instance_id))
    }

    pub fn list(&self) -> Vec<PluginSummary> {
        let mut plugins = Vec::new();

        for status in self.supervisor.list() {
            let Some(metadata) = self.metadata.get(&status.plugin_id) else {
                continue;
            };

            let capabilities = self
                .supervisor
                .connection(&status.plugin_id)
                .map(|connection| {
                    connection
                        .effective_capabilities()
                        .into_iter()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            plugins.push(PluginSummary {
                id: status.plugin_id,

                name: metadata.name.clone(),

                version: metadata.version.clone(),

                state: map_state(status.state),

                capabilities,
            });
        }

        plugins.sort_by(|a, b| a.id.cmp(&b.id));

        plugins
    }

    pub fn connection(&self, plugin_id: &str) -> Result<PluginConnectionService> {
        Ok(self.supervisor.connection(plugin_id)?)
    }

    pub fn subscribe_events(&self) -> tokio::sync::broadcast::Receiver<RuntimeEvent> {
        self.supervisor.subscribe_events()
    }
}

impl PluginManager {
    pub async fn check_health(&self, plugin_id: &str) -> Result<()> {
        let connection = self.connection(plugin_id)?;

        let response = connection
            .send_command(Command::Health(HealthRequest {}))
            .await?;

        let Response::Health(health) = response else {
            bail!("Unexpected health response");
        };

        ensure!(health.healthy, "Plugin reported unhealthy status");

        tracing::info!(
            plugin_id = %plugin_id,
            uptime_seconds = health.uptime_seconds,
            "Plugin health check passed"
        );

        Ok(())
    }

    pub fn plugin_ids(&self) -> Vec<String> {
        let mut ids: Vec<_> = self.metadata.keys().cloned().collect();

        ids.sort();

        ids
    }

    pub fn subscribe_connection(
        &self,
        plugin_id: &str,
    ) -> Result<tokio::sync::watch::Receiver<Option<PluginConnectionService>>> {
        Ok(self.supervisor.subscribe_connection(plugin_id)?)
    }
}

fn map_state(state: ProcessState) -> PluginState {
    match state {
        ProcessState::Starting => PluginState::Starting,

        ProcessState::Running => PluginState::Running,

        ProcessState::Stopping => PluginState::Stopping,

        ProcessState::Stopped => PluginState::Stopped,

        ProcessState::Failed => PluginState::Failed,

        ProcessState::Backoff => PluginState::Backoff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_starting_state() {
        assert_eq!(map_state(ProcessState::Starting), PluginState::Starting,);
    }

    #[test]
    fn maps_running_state() {
        assert_eq!(map_state(ProcessState::Running), PluginState::Running,);
    }

    #[test]
    fn maps_stopping_state() {
        assert_eq!(map_state(ProcessState::Stopping), PluginState::Stopping,);
    }

    #[test]
    fn maps_stopped_state() {
        assert_eq!(map_state(ProcessState::Stopped), PluginState::Stopped,);
    }

    #[test]
    fn maps_failed_state() {
        assert_eq!(map_state(ProcessState::Failed), PluginState::Failed,);
    }

    #[test]
    fn maps_backoff_state() {
        assert_eq!(map_state(ProcessState::Backoff), PluginState::Backoff,);
    }
}
