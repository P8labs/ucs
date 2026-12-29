use std::{path::Path, time::Duration};

use anyhow::{Context, Result, bail};

use tempfile::TempDir;

use ucs_models::Capability;

use ucs_runtime::{
    connection::PluginConnectionService,
    events::RuntimeEvent,
    manifest::load_plugin,
    security::PluginApproval,
    supervisor::{PluginStatus, PluginSupervisor, ProcessState, SupervisorConfig},
};

pub struct DevHost {
    supervisor: PluginSupervisor,
    plugin_id: String,
    _root: TempDir,
}

impl DevHost {
    pub fn new(package_directory: impl AsRef<Path>) -> Result<Self> {
        let plugin = load_plugin(package_directory).context("Failed to load plugin package")?;

        let plugin_id = plugin.manifest.plugin.id.clone();

        let mut approval = PluginApproval::denied(&plugin.manifest);

        approval.capabilities.extend([
            Capability::SendText,
            Capability::ReceiveText,
            Capability::ListConversations,
        ]);

        let root = tempfile::Builder::new()
            .prefix("ucs-dev-")
            .tempdir_in("/tmp")?;

        let config = SupervisorConfig::new(root.path().join("runtime"), root.path().join("data"));

        let mut supervisor = PluginSupervisor::new(config);

        supervisor.register(plugin, approval)?;

        Ok(Self {
            supervisor,
            plugin_id,
            _root: root,
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn status(&self) -> Result<PluginStatus> {
        Ok(self.supervisor.status(&self.plugin_id)?)
    }

    pub fn connection(&self) -> Result<PluginConnectionService> {
        Ok(self.supervisor.connection(&self.plugin_id)?)
    }
}

impl DevHost {
    pub async fn start(&mut self) -> Result<()> {
        self.supervisor.start(&self.plugin_id).await?;

        self.wait_until_running().await
    }

    pub fn subscribe_events(&self) -> tokio::sync::broadcast::Receiver<RuntimeEvent> {
        self.supervisor.subscribe_events()
    }

    async fn wait_until_running(&self) -> Result<()> {
        let mut status = self.supervisor.subscribe_status(&self.plugin_id)?;

        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let current = status.borrow_and_update().clone();

                match current.state {
                    ProcessState::Running => {
                        return Ok(());
                    }

                    ProcessState::Failed => {
                        bail!("Plugin failed: {:?}", current.last_error,);
                    }

                    ProcessState::Stopped => {
                        bail!("Plugin stopped before readiness");
                    }

                    _ => {}
                }

                status.changed().await?;
            }
        })
        .await
        .context("Plugin readiness timed out")?
    }

    pub async fn restart(&mut self) -> Result<()> {
        self.supervisor.restart(&self.plugin_id).await?;

        self.wait_until_running().await
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        self.supervisor.shutdown_all().await?;

        Ok(())
    }
}
