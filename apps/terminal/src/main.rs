mod app;
mod command;

use anyhow::{Context, Result};

use tokio::io::{self, AsyncBufReadExt, BufReader};

use ucs_client::{Client, ClientConfig, ClientSender};
use ucs_crypto::IdentityStore;
use ucs_protocol::RelayPacket;

use app::App;
use command::Command;

const DEFAULT_RELAY: &str = "127.0.0.1:7443";
const MAX_MESSAGE_SIZE: usize = 4096;

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);

    let address = args
        .next()
        .context("Usage: ucs-terminal <address> [relay]")?;

    let relay = args.next().unwrap_or_else(|| DEFAULT_RELAY.to_owned());

    let ca_certificate = std::env::var("UCS_TLS_CA").context("UCS_TLS_CA is required")?;
    let server_name =
        std::env::var("UCS_TLS_SERVER_NAME").context("UCS_TLS_SERVER_NAME is required")?;

    let config = ClientConfig::new(server_name, ca_certificate);

    let identity_store = IdentityStore::new()?;
    let identity = identity_store.load_or_create(&address)?;

    let address = address.to_ascii_lowercase();

    if std::env::var("UCS_PRINT_PUBLIC_KEY").as_deref() == Ok("1") {
        println!("{}", hex::encode(identity.public_key()));
        return Ok(());
    }

    println!("[UCS] Identity: {}", identity.fingerprint());
    println!("[UCS] Connecting to {relay}...");

    let client = Client::connect(relay.as_str(), address, &identity, &config).await?;

    let mut app = App::new(client.address().to_owned());

    let (mut sender, mut receiver) = client.split();

    let mut lines = BufReader::new(io::stdin()).lines();

    print_banner(&app);

    loop {
        tokio::select! {
            line = lines.next_line() => {
                let Some(line) = line? else {
                    break;
                };

                let command = Command::parse(&line);

                if !handle_command(
                    command,
                    &mut app,
                    &mut sender,
                ).await? {
                    break;
                }
            }

            packet = receiver.recv() => {
                match packet {
                    Ok(packet) => {
                        handle_packet(packet, &mut app);
                    }

                    Err(error) => {
                        println!("[ERROR] {error}");
                        break;
                    }
                }
            }

            _ = tokio::signal::ctrl_c() => {
                break;
            }
        }
    }

    if let Some(session) = &app.session {
        let _ = sender.disconnect(session.id).await;
    }

    println!("[UCS] Disconnected.");

    Ok(())
}

fn print_banner(app: &App) {
    println!();
    println!("========================================");
    println!("  UCS - UNIVERSAL COMMUNICATION SYSTEM");
    println!("  VERSION 0.1.0");
    println!("========================================");
    println!("  ADDRESS : {}", app.address);
    println!("  STATUS  : ONLINE");
    println!("  TRANSPORT  : TLS 1.3");
    println!("  KEX        : X25519MLKEM768");
    println!("  RELAY AUTH : VERIFIED");
    println!("  CLIENT AUTH: SIGNATURE VERIFIED");
    println!("  ADDRESS PIN: NOT IMPLEMENTED");
    println!("  E2EE       : DISABLED");
    println!("========================================");
    println!("Type /help for available commands.");
    println!();
}

fn print_help() {
    println!(
        "\
/connect <address>  Request a conversation
/accept [id]        Accept incoming request
/reject [id]        Reject incoming request
/requests           List pending requests
/disconnect         Close active session
/status             Show connection status
/ping               Test relay connection
/help               Show commands
/quit               Exit UCS

Type any normal text to send a message."
    );
}

async fn handle_command(
    command: Command,
    app: &mut App,
    sender: &mut ClientSender,
) -> Result<bool> {
    match command {
        Command::Connect(address) => {
            sender.request(&address).await?;

            println!("[UCS] Connection request submitted for {address}");
        }

        Command::Accept(id) => {
            if let Some(id) = app.request_id(id) {
                sender.accept(id).await?;
                app.remove_request(id);
            } else {
                println!("[UCS] No matching request.");
            }
        }

        Command::Reject(id) => {
            if let Some(id) = app.request_id(id) {
                sender.reject(id).await?;
                app.remove_request(id);

                println!("[UCS] Rejection submitted.");
            } else {
                println!("[UCS] No matching request.");
            }
        }

        Command::Requests => {
            if app.requests.is_empty() {
                println!("[UCS] No pending requests.");
            }

            for request in &app.requests {
                println!("{}  {}", request.id, request.from,);
            }
        }

        Command::Disconnect => {
            if let Some(session) = &app.session {
                sender.disconnect(session.id).await?;
            } else {
                println!("[UCS] No active session.");
            }
        }

        Command::Status => {
            println!("Address: {}", app.address);
            println!("Status: Online");

            match &app.session {
                Some(session) => {
                    println!("Peer: {}", session.peer);
                    println!("Session: {}", session.id);
                }

                None => {
                    println!("Session: None");
                }
            }

            println!("Pending requests: {}", app.requests.len());
        }

        Command::Ping => {
            let nonce = app.next_ping_nonce();

            sender.ping(nonce).await?;

            println!("[UCS] Ping #{nonce}");
        }

        Command::Message(message) => {
            if message.len() > MAX_MESSAGE_SIZE {
                println!("[UCS] Message exceeds 4096 bytes.");
                return Ok(true);
            }

            if let Some(session) = &app.session {
                sender
                    .send_data(session.id, message.as_bytes().to_vec())
                    .await?;

                println!("[YOU] {}", safe_text(&message));
            } else {
                println!("[UCS] No active session. Use /connect first.");
            }
        }

        Command::Help => print_help(),

        Command::Quit => return Ok(false),

        Command::Invalid(message) => {
            println!("[ERROR] {message}");
        }

        Command::Empty => {}
    }

    Ok(true)
}

fn handle_packet(packet: RelayPacket, app: &mut App) {
    match packet {
        RelayPacket::AuthChallenge { .. } => {
            println!("[ERROR] Unexpected authentication challenge");
        }
        RelayPacket::IncomingRequest { request_id, from } => {
            println!();
            println!("[UCS] Incoming request from {from}");
            println!("[UCS] Use /accept or /reject");

            app.add_request(request_id, from);
        }
        RelayPacket::PersonalResponse { .. } => {
            println!("Personal response received");
        }

        RelayPacket::PersonalEvent { .. } => {
            println!("Personal event received");
        }
        RelayPacket::SessionCreated {
            session_id,
            peer,
            initiator: _,
        } => {
            println!();
            println!("[UCS] Connected to {peer}");
            println!("[UCS] Session: {session_id}");
            println!("[UCS] Transport encryption active.");
            println!("[UCS] End-to-end encryption disabled.");
            println!();

            app.set_session(session_id, peer);
        }

        RelayPacket::Data {
            session_id,
            payload,
        } => {
            let Some(session) = &app.session else {
                return;
            };

            if session.id != session_id {
                return;
            }

            match String::from_utf8(payload) {
                Ok(message) => {
                    println!("[{}] {}", session.peer, safe_text(&message),);
                }

                Err(_) => {
                    println!("[UCS] Received invalid UTF-8.");
                }
            }
        }

        RelayPacket::SessionClosed { session_id } => {
            app.close_session(session_id);

            println!("[UCS] Session closed: {session_id}");
        }

        RelayPacket::RequestRejected { request_id } => {
            println!("[UCS] Request rejected: {request_id}");
        }

        RelayPacket::Pong { nonce } => {
            println!("[UCS] Pong #{nonce}");
        }

        RelayPacket::Error { code, message } => {
            println!("[RELAY:{code}] {}", safe_text(&message),);
        }

        RelayPacket::Welcome { .. } => {}
    }
}

// Prevent remote messages from injecting terminal
// escape sequences or control characters.
fn safe_text(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}
