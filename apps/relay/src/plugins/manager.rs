use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result, bail, ensure};

use tempfile::TempDir;

use ucs_plugin_protocol::v1::{HealthRequest, host_command::Command, plugin_response::Response};
use ucs_protocol::personal::{PluginState, PluginSummary};

use ucs_runtime::{
    connection::PluginConnectionService,
    events::RuntimeEvent,
    supervisor::{PluginSupervisor, ProcessState, SupervisorConfig},
};

use super::{approvals::ApprovalStore, config::PluginConfig, discovery::discover};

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
        let packages = discover(&config.packages_directory)?;

        let approvals = ApprovalStore::load(&config.approvals_file)?;

        // Resolve existing path prefixes to catch directory
        // aliases before the runtime creates writable data.
        let packages_root = resolve_directory(&config.packages_directory)?;

        let data_root = resolve_directory(&config.data_directory)?;

        ensure!(
            !packages_root.starts_with(&data_root) && !data_root.starts_with(&packages_root),
            "Plugin package and data directories overlap"
        );

        let runtime_directory = tempfile::Builder::new()
            .prefix("ucs-relay-")
            .tempdir_in("/tmp")
            .context("Unable to create plugin runtime directory")?;

        let supervisor_config =
            SupervisorConfig::new(runtime_directory.path().join("runtime"), data_root);

        let mut supervisor = PluginSupervisor::new(supervisor_config);

        let mut metadata = HashMap::new();

        for plugin in packages {
            let plugin_id = plugin.manifest.plugin.id.clone();

            let Some(approval) = approvals.approval_for(&plugin)? else {
                tracing::info!(
                    %plugin_id,
                    "Skipping unapproved or disabled plugin"
                );

                continue;
            };

            let plugin_metadata = PluginMetadata {
                name: plugin.manifest.plugin.name.clone(),

                version: plugin.manifest.plugin.version.clone(),
            };

            supervisor.register(plugin, approval)?;

            metadata.insert(plugin_id.clone(), plugin_metadata);

            tracing::info!(
                %plugin_id,
                "Approved plugin registered"
            );
        }

        tracing::info!(
            registered_plugins = metadata.len(),
            "Plugin discovery completed"
        );

        Ok(Self {
            supervisor,
            metadata,
            _runtime_directory: runtime_directory,
        })
    }

    pub async fn start_all(&mut self) -> Result<()> {
        for plugin_id in self.plugin_ids() {
            tracing::info!(
                %plugin_id,
                "Starting plugin"
            );

            let result = async {
                self.start_plugin(&plugin_id).await?;

                self.check_health(&plugin_id).await?;

                Ok::<(), anyhow::Error>(())
            }
            .await;

            if let Err(error) = result {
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

fn resolve_directory(path: &std::path::Path) -> Result<std::path::PathBuf> {
    use std::{io::ErrorKind, path::Component};

    ensure!(path.is_absolute(), "Plugin directory must be absolute");

    ensure!(
        !path
            .components()
            .any(|component| { matches!(component, Component::ParentDir) }),
        "Parent directory components are not allowed"
    );

    match path.canonicalize() {
        Ok(path) => Ok(path),

        Err(error) if error.kind() == ErrorKind::NotFound => {
            let parent = path.parent().context("Invalid plugin directory")?;

            let name = path.file_name().context("Invalid directory name")?;

            Ok(resolve_directory(parent)?.join(name))
        }

        Err(error) => Err(error.into()),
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
