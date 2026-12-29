mod account;
mod config;
mod connection;
mod conversation;
mod events;
mod handler;
mod message;

use anyhow::Result;

use config::Config;
use connection::Connection;
use handler::Handler;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();

    let config = Config::from_env()?;

    tracing::info!(
        socket_path = %config.socket_path.display(),
        socket_exists = config.socket_path.exists(),
        data_directory = %config.data_directory.display(),
        "Plugin environment"
    );

    match std::fs::read_dir("/run/ucs") {
        Ok(entries) => {
            for entry in entries.flatten() {
                eprintln!("Sandbox entry: {}", entry.path().display(),);
            }
        }

        Err(error) => {
            eprintln!("Cannot inspect /run/ucs: {error}");
        }
    }

    tracing::info!(
        plugin_id = %config.plugin_id,
        instance_id = %config.instance_id,

        "Starting Echo plugin"
    );

    let mut connection = Connection::connect(&config).await?;

    connection.handshake(&config).await?;

    tracing::info!("Echo plugin ready");

    connection.run(Handler::new()).await?;

    tracing::info!("Echo plugin stopped");

    Ok(())
}
