use std::io::{self, Write};

use anyhow::Result;

use tokio::io::{AsyncBufReadExt, BufReader};

use ucs_plugin_protocol::v1::{HealthRequest, host_command::Command, plugin_response::Response};

use crate::{account::AccountSession, host::DevHost};

pub async fn run(host: &mut DevHost) -> Result<()> {
    let stdin = BufReader::new(tokio::io::stdin());
    let mut account = AccountSession::default();

    let mut lines = stdin.lines();
    print_help();

    loop {
        print!("\nucs> ");
        io::stdout().flush()?;

        let Some(line) = lines.next_line().await? else {
            break;
        };

        let command = line.trim();

        let result = match command {
            "" => continue,
            "connect" => account.connect(host, "Echo").await,

            "account" => {
                account.show();
                Ok(())
            }

            "restore" => account.restore(host).await,

            "disconnect" => account.disconnect(host).await,

            "remove" => account.remove(host).await,
            "health" => health(host).await,

            "status" => status(host),

            "capabilities" => capabilities(host),

            "restart" => {
                account.clear();
                restart(host).await
            }

            "help" => {
                print_help();
                Ok(())
            }

            "quit" | "exit" => break,

            _ => {
                println!("Unknown command. Type 'help'.");

                Ok(())
            }
        };

        if let Err(error) = result {
            eprintln!("Error: {error:#}");
        }
    }

    Ok(())
}
async fn health(host: &DevHost) -> Result<()> {
    let connection = host.connection()?;

    let response = connection
        .send_command(Command::Health(HealthRequest {}))
        .await?;

    match response {
        Response::Health(health) => {
            println!("healthy: {}", health.healthy,);

            println!("uptime: {}s", health.uptime_seconds,);

            println!("detail: {}", health.detail,);
        }

        _ => {
            anyhow::bail!("Unexpected health response");
        }
    }

    Ok(())
}
fn status(host: &DevHost) -> Result<()> {
    let status = host.status()?;

    println!("plugin: {}", status.plugin_id,);

    println!("state: {:?}", status.state,);

    println!("pid: {:?}", status.pid,);

    println!("restart attempts: {}", status.restart_attempts,);

    if let Some(error) = status.last_error {
        println!("last error: {error}");
    }

    Ok(())
}
fn capabilities(host: &DevHost) -> Result<()> {
    let connection = host.connection()?;

    let mut capabilities: Vec<_> = connection
        .effective_capabilities()
        .iter()
        .map(|capability| format!("{capability:?}"))
        .collect();

    capabilities.sort();

    println!("Effective capabilities:");

    for capability in capabilities {
        println!("  - {capability}");
    }

    Ok(())
}

async fn restart(host: &mut DevHost) -> Result<()> {
    println!("Restarting plugin...");

    host.restart().await?;

    println!("[READY] {}", host.plugin_id(),);

    Ok(())
}

fn print_help() {
    println!("\nAvailable commands:");

    println!("  health        Check plugin health");
    println!("  connect       Create Echo account");
    println!("  account       Show selected account");
    println!("  disconnect    Disconnect account");
    println!("  restore       Reconnect account");
    println!("  remove        Remove account");
    println!("  status        Show plugin status");
    println!("  capabilities  Show effective capabilities");
    println!("  restart       Restart the plugin");
    println!("  help          Show available commands");
    println!("  quit          Shut down UCS");
}
