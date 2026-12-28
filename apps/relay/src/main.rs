mod connection;
mod router;
mod server;
mod state;

use anyhow::Result;

const DEFAULT_BIND: &str = "127.0.0.1:7443";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let bind = std::env::var("UCS_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_owned());
    server::run(&bind).await
}
