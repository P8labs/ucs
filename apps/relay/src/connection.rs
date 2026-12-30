use std::{sync::Arc, time::Duration};

use anyhow::{Result, bail};
use futures_util::{SinkExt, StreamExt};
use tokio::{net::TcpStream, sync::mpsc, time::timeout};
use tokio_rustls::server::TlsStream;
use tokio_util::codec::Framed;
use tracing::info;
use ucs_protocol::{ClientPacket, Packet, RelayCodec, RelayPacket};
use uuid::Uuid;

use crate::{
    router,
    security::AccessControl,
    state::{Client, SharedState},
};

type Transport = Framed<TlsStream<TcpStream>, RelayCodec>;

const CHANNEL_CAPACITY: usize = 64;
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn handle(
    stream: TlsStream<TcpStream>,
    state: SharedState,
    access: Arc<AccessControl>,
) -> Result<()> {
    let mut framed = Framed::new(stream, RelayCodec::new());

    let first = timeout(HELLO_TIMEOUT, framed.next()).await?;

    let Some(first) = first else {
        return Ok(());
    };

    let packet = first?;

    let ClientPacket::Hello { address } = packet.body else {
        bail!("Expected Hello packet");
    };

    let address = address.to_ascii_lowercase();

    if !valid_address(&address) {
        timeout(
            WRITE_TIMEOUT,
            framed.send(Packet::new(RelayPacket::Error {
                code: 400,
                message: "Invalid address".into(),
            })),
        )
        .await??;

        return Ok(());
    }

    let connection_id = Uuid::new_v4();

    let (tx, rx) = mpsc::channel(CHANNEL_CAPACITY);

    let registered = {
        let mut state = state.lock().await;

        if state.clients.contains_key(&address) {
            false
        } else {
            state.clients.insert(
                address.clone(),
                Client {
                    id: connection_id,
                    sender: tx,
                },
            );

            true
        }
    };

    if !registered {
        timeout(
            WRITE_TIMEOUT,
            framed.send(Packet::new(RelayPacket::Error {
                code: 409,
                message: "Address already connected".into(),
            })),
        )
        .await??;

        return Ok(());
    }

    info!(%address, "Client connected");

    let result = run_connection(framed, &address, state.clone(), rx, access).await;

    // Always clean up, including after I/O errors.
    state.lock().await.remove_client(&address, connection_id);

    info!(%address, "Client disconnected");

    result
}

async fn run_connection(
    mut framed: Transport,
    address: &str,
    state: SharedState,
    mut rx: mpsc::Receiver<RelayPacket>,
    access: Arc<AccessControl>,
) -> Result<()> {
    timeout(
        WRITE_TIMEOUT,
        framed.send(Packet::new(RelayPacket::Welcome {
            address: address.to_owned(),
            mode: access.mode(),
        })),
    )
    .await??;

    let (mut writer, mut reader) = framed.split();

    let read_loop = async {
        while let Some(incoming) = reader.next().await {
            let packet = incoming?;

            let mut state = state.lock().await;

            router::route(&mut state, address, packet.body);
        }

        Ok::<(), anyhow::Error>(())
    };

    let write_loop = async {
        while let Some(outgoing) = rx.recv().await {
            timeout(WRITE_TIMEOUT, writer.send(Packet::new(outgoing))).await??;
        }

        Ok::<(), anyhow::Error>(())
    };

    tokio::select! {
        result = read_loop => result,
        result = write_loop => result,
    }
}

fn valid_address(address: &str) -> bool {
    if address.is_empty() || address.len() > 253 {
        return false;
    }

    address.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}
