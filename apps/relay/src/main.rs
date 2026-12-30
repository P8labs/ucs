mod config;
mod connection;

mod personal;
mod router;
mod security;
mod server;
mod state;
mod storage;

#[cfg(target_os = "linux")]
mod plugins;
#[cfg(target_os = "linux")]
use plugins::{PluginConfig, PluginManager};

use crate::{config::RelayConfig, personal::PersonalEventHub, storage::RelayStorage};
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let config = RelayConfig::from_env()?;

    let storage = RelayStorage::open().await?;
    let identities = storage.identities().clone();
    let personal_events = PersonalEventHub::new();

    #[cfg(target_os = "linux")]
    let mut plugin_manager = {
        use ucs_protocol::RelayMode;

        let plugin_config = PluginConfig::from_env()?;

        match (config.access.mode(), plugin_config) {
            (RelayMode::Personal, Some(config)) => Some(PluginManager::new(config)?),
            (RelayMode::Public, Some(_)) => {
                anyhow::bail!("Plugins require UCS_MODE=personal");
            }
            (_, None) => None,
        }
    };

    #[cfg(not(target_os = "linux"))]
    if config.access.mode() == RelayMode::Personal {
        anyhow::bail!("Personal mode currently requires Linux");
    }

    #[cfg(target_os = "linux")]
    let plugin_event_task = plugin_manager.as_ref().map(|manager| {
        let receiver = manager.subscribe_events();

        tokio::spawn(plugins::events::listen(receiver))
    });

    #[cfg(target_os = "linux")]
    if let Some(manager) = plugin_manager.as_mut() {
        manager.start_all().await?;
        let health_result = manager.check_health("org.ucs.echo").await;

        if let Err(error) = health_result {
            if let Err(cleanup_error) = manager.shutdown().await {
                tracing::error!(
                    error = %cleanup_error,
                    "Plugin cleanup failed"
                );
            }

            return Err(error);
        }

        for plugin in manager.list() {
            tracing::info!(
                plugin_id = %plugin.id,
                name = %plugin.name,
                version = %plugin.version,
                state = ?plugin.state,
                capabilities = ?plugin.capabilities,
                "Registered plugin"
            );
        }
    }

    let server_result: anyhow::Result<()> = tokio::select! {
        result = server::run(config, identities, personal_events.clone()) => {
            result
        }

        signal = tokio::signal::ctrl_c() => {
            signal?;

            tracing::info!(
                "Relay shutdown requested"
            );

            Ok(())
        }
    };

    #[cfg(target_os = "linux")]
    let plugin_shutdown_result = match plugin_manager.as_mut() {
        Some(manager) => manager.shutdown().await,

        None => Ok(()),
    };

    #[cfg(target_os = "linux")]
    if let Some(task) = plugin_event_task {
        task.abort();

        let _ = task.await;
    }

    #[cfg(target_os = "linux")]
    plugin_shutdown_result?;

    storage.close().await;

    server_result?;

    tracing::info!("UCS relay stopped");

    Ok(())
}
