use std::sync::Arc;

use anyhow::Result;
use tokio::sync::Semaphore;
use tracing::{info, warn};

use crate::{config::RelayConfig, connection, state::RelayState};

const MAX_CONNECTIONS: usize = 256;

pub async fn run(config: RelayConfig) -> Result<()> {
    let access = Arc::new(config.access);
    let listener = tokio::net::TcpListener::bind(config.bind).await?;

    tracing::info!(
        mode = ?access.mode(),
        address = %config.bind,
        "UCS relay listening"
    );

    let state = RelayState::shared();
    let limit = Arc::new(Semaphore::new(MAX_CONNECTIONS));

    loop {
        let (stream, peer) = listener.accept().await?;

        let Ok(permit) = limit.clone().try_acquire_owned() else {
            warn!(%peer, "Connection limit reached");
            continue;
        };

        let state = state.clone();
        let access = Arc::clone(&access);

        tokio::spawn(async move {
            let _permit = permit;

            if let Err(error) = connection::handle(stream, state, access).await {
                warn!(
                    %peer,
                    %error,
                    "Connection failed"
                );
            }
        });
    }
}
