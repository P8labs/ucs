use std::sync::Arc;

use anyhow::Result;
use tokio::{net::TcpListener, sync::Semaphore};
use tracing::{info, warn};

use crate::{connection, state::RelayState};

const MAX_CONNECTIONS: usize = 256;

pub async fn run(bind: &str) -> Result<()> {
    let listener = TcpListener::bind(bind).await?;

    let state = RelayState::shared();

    let limit = Arc::new(Semaphore::new(MAX_CONNECTIONS));

    info!(
        address = %listener.local_addr()?,
        "UCS relay listening"
    );

    loop {
        let (stream, peer) = listener.accept().await?;

        let Ok(permit) = limit.clone().try_acquire_owned() else {
            warn!(%peer, "Connection limit reached");
            continue;
        };

        let state = state.clone();

        tokio::spawn(async move {
            let _permit = permit;

            if let Err(error) = connection::handle(stream, state).await {
                warn!(
                    %peer,
                    %error,
                    "Connection failed"
                );
            }
        });
    }
}
