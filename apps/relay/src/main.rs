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
use std::sync::Arc;

#[cfg(target_os = "linux")]
use tokio::sync::RwLock;

#[cfg(target_os = "linux")]
use plugins::{PluginConfig, PluginManager};

use anyhow::Result;
use ucs_protocol::RelayMode;

use crate::{config::RelayConfig, personal::PersonalService, storage::RelayStorage};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_target(false).init();

    if std::env::args().skip(1).any(|arg| arg == "--init-storage") {
        #[cfg(target_os = "linux")]
        {
            let directory = storage::path::data_path()?;
            storage::unlock::initialize(&directory).await?;

            return Ok(());
        }

        #[cfg(not(target_os = "linux"))]
        anyhow::bail!("Secure storage initialization requires Linux");
    }

    let config = RelayConfig::from_env()?;

    #[cfg(not(target_os = "linux"))]
    if config.access.mode() == RelayMode::Personal {
        anyhow::bail!("Personal mode currently requires Linux");
    }

    let storage = RelayStorage::open(config.access.mode()).await?;
    let identities = storage.identities().clone();

    #[cfg(target_os = "linux")]
    let plugin_manager = {
        let plugin_config = PluginConfig::from_env()?;

        match (config.access.mode(), plugin_config) {
            (RelayMode::Personal, Some(config)) => Some(PluginManager::new(config)?),

            (RelayMode::Public, Some(_)) => {
                anyhow::bail!("Plugins require UCS_MODE=personal");
            }

            (_, None) => None,
        }
    };

    // Subscribe before starting plugins so startup
    // events are not missed.
    #[cfg(target_os = "linux")]
    let plugin_event_task = plugin_manager.as_ref().map(|manager| {
        let receiver = manager.subscribe_events();

        tokio::spawn(plugins::events::listen(receiver))
    });

    // Initialize plugins before sharing the manager.
    #[cfg(target_os = "linux")]
    let plugin_manager = {
        match plugin_manager {
            Some(mut manager) => {
                let startup_result = async {
                    manager.start_all().await?;

                    manager.check_health("org.ucs.echo").await?;

                    Ok::<(), anyhow::Error>(())
                }
                .await;

                if let Err(error) = startup_result {
                    if let Err(cleanup_error) = manager.shutdown().await {
                        tracing::error!(
                            error = %cleanup_error,
                            "Plugin cleanup failed"
                        );
                    }

                    if let Some(task) = plugin_event_task {
                        task.abort();
                        let _ = task.await;
                    }

                    storage.close().await;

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

                Some(Arc::new(RwLock::new(manager)))
            }

            None => None,
        }
    };

    #[cfg(target_os = "linux")]
    let personal_service = match &plugin_manager {
        Some(manager) => PersonalService::with_plugins(Arc::clone(manager)),
        None => PersonalService::new(),
    };

    #[cfg(not(target_os = "linux"))]
    let personal_service = PersonalService::new();

    let server_result: Result<()> = tokio::select! {
        result = server::run(
            config,
            identities,
            personal_service,
        ) => {
            result
        }

        signal = tokio::signal::ctrl_c() => {
            match signal {
                Ok(()) => {
                    tracing::info!(
                        "Relay shutdown requested"
                    );

                    Ok(())
                }

                Err(error) => Err(error.into()),
            }
        }
    };

    #[cfg(target_os = "linux")]
    let plugin_shutdown_result = match &plugin_manager {
        Some(manager) => {
            let mut manager = manager.write().await;
            manager.shutdown().await
        }

        None => Ok(()),
    };

    #[cfg(target_os = "linux")]
    if let Some(task) = plugin_event_task {
        task.abort();

        let _ = task.await;
    }

    storage.close().await;

    #[cfg(target_os = "linux")]
    if let Err(error) = &plugin_shutdown_result {
        tracing::error!(
            %error,
            "Plugin shutdown failed"
        );
    }

    server_result?;

    #[cfg(target_os = "linux")]
    plugin_shutdown_result?;

    tracing::info!("UCS relay stopped");

    Ok(())
}
