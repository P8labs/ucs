mod connection;
#[cfg(target_os = "linux")]
mod plugins;
mod router;
mod server;
mod state;

use anyhow::Result;
#[cfg(target_os = "linux")]
use plugins::{PluginConfig, PluginManager};

const DEFAULT_BIND: &str = "127.0.0.1:7443";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let bind = std::env::var("UCS_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_owned());

    #[cfg(target_os = "linux")]
    let mut plugin_manager = match PluginConfig::from_env()? {
        Some(config) => Some(PluginManager::new(config)?),

        None => None,
    };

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
        result = server::run(&bind) => {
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

    server_result?;

    tracing::info!("UCS relay stopped");

    Ok(())

    // server::run(&bind).await
}
