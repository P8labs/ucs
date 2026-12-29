mod config;
mod connection;
mod handler;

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
