mod account;
mod console;
mod conversation;
mod events;
mod host;
mod message;

use std::path::PathBuf;

use anyhow::Result;

use host::DevHost;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();

    println!("UCS DEVELOPMENT HOST v{}", env!("CARGO_PKG_VERSION"),);

    println!("────────────────────────────");

    let package_directory = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dist/plugins/echo"));

    println!("Loading plugin from {}...", package_directory.display(),);

    let mut host = DevHost::new(package_directory)?;

    let receiver = host.subscribe_events();
    let event_task = tokio::spawn(events::listen(receiver));

    println!("Registered {}", host.plugin_id(),);

    println!("Starting plugin...");

    let result = async {
        host.start().await?;

        println!("\n[READY] {}", host.plugin_id(),);

        tokio::select! {
            result = console::run(&mut host) => {
                result
            }

            result = tokio::signal::ctrl_c() => {
                result?;

                println!("\nInterrupted.");

                Ok(())
            }
        }
    }
    .await;

    println!("\nStopping plugin...");

    let shutdown_result = host.shutdown().await;

    event_task.abort();
    let _ = event_task.await;

    shutdown_result?;

    println!("Shutdown complete.");

    result
}
