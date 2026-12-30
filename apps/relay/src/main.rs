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

    // Explicit storage initialization.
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
    let mode = config.access.mode();

    #[cfg(not(target_os = "linux"))]
    if mode == RelayMode::Personal {
        anyhow::bail!("Personal mode currently requires Linux");
    }

    // Open storage and load persistent identities.
    let storage = RelayStorage::open(mode).await?;
    let identities = storage.identities().clone();

    // Load persistent accounts before starting plugins.
    #[cfg(target_os = "linux")]
    let mut personal_service = match mode {
        RelayMode::Personal => {
            let repository = storage
                .account_repository()
                .ok_or_else(|| anyhow::anyhow!("Personal storage repository unavailable"))?;

            PersonalService::persistent(repository).await?
        }

        RelayMode::Public => PersonalService::new(),
    };

    #[cfg(not(target_os = "linux"))]
    let personal_service = PersonalService::new();

    // Configure the plugin runtime.
    #[cfg(target_os = "linux")]
    let plugin_manager = {
        let plugin_config = PluginConfig::from_env()?;

        match (mode, plugin_config) {
            (RelayMode::Personal, Some(config)) => Some(PluginManager::new(config)?),

            (RelayMode::Public, Some(_)) => {
                anyhow::bail!("Plugins require UCS_MODE=personal");
            }

            (_, None) => None,
        }
    };

    // Subscribe before starting plugins.
    #[cfg(target_os = "linux")]
    let plugin_event_receiver = plugin_manager
        .as_ref()
        .map(|manager| manager.subscribe_events());

    // #[cfg(target_os = "linux")]
    // let plugin_event_task = plugin_manager.as_ref().map(|manager| {
    //     let receiver = manager.subscribe_events();
    //     let service = personal_service.clone();
    //     tokio::spawn(plugins::events::listen(receiver, service))
    // });

    // Start and validate configured plugins.
    #[cfg(target_os = "linux")]
    let plugin_manager = match plugin_manager {
        Some(mut manager) => {
            let startup_result = async {
                manager.start_all().await?;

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
    };

    // Attach plugins to the EXISTING persistent service.
    #[cfg(target_os = "linux")]
    if let Some(manager) = &plugin_manager {
        personal_service.attach_plugins(Arc::clone(manager));
    }

    // Start processing authenticated plugin events.
    #[cfg(target_os = "linux")]
    let plugin_event_task = plugin_event_receiver.map(|receiver| {
        let service = personal_service.clone();

        tokio::spawn(plugins::events::listen(receiver, service))
    });

    // Recover accounts without blocking the relay listener.
    #[cfg(target_os = "linux")]
    let recovery_task = if mode == RelayMode::Personal && plugin_manager.is_some() {
        let service = personal_service.clone();

        Some(tokio::spawn(async move {
            service.recover_accounts().await;
        }))
    } else {
        None
    };

    // Run the relay until failure or shutdown.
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

    // Stop recovery before shutting down plugins.
    #[cfg(target_os = "linux")]
    if let Some(task) = recovery_task {
        task.abort();
        let _ = task.await;
    }

    // Shut down plugin processes.
    #[cfg(target_os = "linux")]
    let plugin_shutdown_result = match &plugin_manager {
        Some(manager) => {
            let mut manager = manager.write().await;

            manager.shutdown().await
        }

        None => Ok(()),
    };

    // Stop the plugin event listener.
    #[cfg(target_os = "linux")]
    if let Some(task) = plugin_event_task {
        task.abort();
        let _ = task.await;
    }

    // Close persistent storage last.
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
