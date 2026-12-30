use std::sync::Arc;

use anyhow::{Context, Result};

use tokio::sync::Semaphore;

use tracing::{info, warn};

use ucs_storage::IdentityRegistry;
use ucs_transport::tls::{accept_tls, server_acceptor};

use crate::{config::RelayConfig, connection, personal::PersonalService, state::RelayState};

const MAX_CONNECTIONS: usize = 256;

pub async fn run(
    config: RelayConfig,
    identities: IdentityRegistry,
    personal_service: PersonalService,
) -> Result<()> {
    let acceptor = server_acceptor(&config.tls_certificate, &config.tls_private_key)
        .context("Failed to initialize relay TLS")?;

    let access = Arc::new(config.access);

    let listener = tokio::net::TcpListener::bind(config.bind).await?;

    info!(
        mode = ?access.mode(),
        address = %config.bind,
        tls = "1.3",
        key_exchange = "X25519MLKEM768",
        "UCS relay listening"
    );

    let state = RelayState::shared();

    let limit = Arc::new(Semaphore::new(MAX_CONNECTIONS));

    loop {
        let (stream, peer) = listener.accept().await?;
        let identities = identities.clone();
        let personal_service = personal_service.clone();

        let Ok(permit) = limit.clone().try_acquire_owned() else {
            warn!(
                %peer,
                "Connection limit reached"
            );

            continue;
        };

        let state = state.clone();
        let access = Arc::clone(&access);
        let acceptor = acceptor.clone();

        tokio::spawn(async move {
            let _permit = permit;

            let stream = match accept_tls(&acceptor, stream).await {
                Ok(stream) => stream,

                Err(error) => {
                    warn!(
                        %peer,
                        %error,
                        "TLS handshake failed"
                    );

                    return;
                }
            };

            info!(
                %peer,
                "Encrypted transport established"
            );

            if let Err(error) =
                connection::handle(stream, state, access, identities, personal_service).await
            {
                warn!(
                    %peer,
                    %error,
                    "Connection failed"
                );
            }
        });
    }
}
