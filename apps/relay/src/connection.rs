use std::{sync::Arc, time::Duration};

use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use tokio::{net::TcpStream, sync::mpsc, time::timeout};
use tokio_rustls::server::TlsStream;
use tokio_util::codec::Framed;
use tracing::info;
use ucs_protocol::{ClientPacket, Packet, RelayCodec, RelayPacket};
use ucs_storage::IdentityRegistry;
use uuid::Uuid;

use crate::{
    router,
    security::{AccessControl, ClientRole, authentication::authenticate, enforce_identity},
    state::{Client, SharedState},
};

type Transport = Framed<TlsStream<TcpStream>, RelayCodec>;

const CHANNEL_CAPACITY: usize = 64;
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn handle(
    stream: TlsStream<TcpStream>,
    state: SharedState,
    access: Arc<AccessControl>,
    identities: IdentityRegistry,
) -> Result<()> {
    let mut transport = Framed::new(stream, RelayCodec::new());

    let authenticated = authenticate(&mut transport, &access).await?;

    if let Err(rejection) = enforce_identity(
        &identities,
        &authenticated.address,
        &authenticated.public_key,
    )
    .await
    {
        let packet = RelayPacket::Error {
            code: rejection.code(),
            message: rejection.message().to_owned(),
        };

        let _ = timeout(WRITE_TIMEOUT, transport.send(Packet::new(packet))).await;

        anyhow::bail!("{}", rejection.message());
    }

    let address = authenticated.address;
    let public_key = authenticated.public_key;

    let role = access.classify(&address, &public_key);

    tracing::debug!(
        address = %address,
        role = ?role,
        "Authenticated client role assigned"
    );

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
                    sender: tx.clone(),
                    public_key,
                },
            );

            true
        }
    };

    if !registered {
        timeout(
            WRITE_TIMEOUT,
            transport.send(Packet::new(RelayPacket::Error {
                code: 409,
                message: "Address already connected".into(),
            })),
        )
        .await??;

        return Ok(());
    }

    info!(
        %address,
        ?role,
        fingerprint = %ucs_crypto::identity::fingerprint(
            &public_key
        ),
        "Client authenticated"
    );

    let result = run_connection(transport, &address, state.clone(), tx, rx, access, role).await;

    state.lock().await.remove_client(&address, connection_id);

    info!(
        %address,
        "Client disconnected"
    );

    result
}

async fn run_connection(
    mut framed: Transport,
    address: &str,
    state: SharedState,
    outbound_sender: mpsc::Sender<RelayPacket>,
    mut rx: mpsc::Receiver<RelayPacket>,
    access: Arc<AccessControl>,
    role: ClientRole,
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

            match packet.body {
                ClientPacket::Personal { request } => {
                    let response = crate::personal::dispatch(&access, role, request);

                    outbound_sender.try_send(RelayPacket::PersonalResponse {
                        response: *response,
                    })?;
                }

                packet => {
                    let mut state = state.lock().await;

                    router::route(&mut state, address, packet);
                }
            }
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
