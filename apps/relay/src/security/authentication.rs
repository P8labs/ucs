use std::time::Duration;

use anyhow::{Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};

use tokio::{net::TcpStream, time::timeout};

use tokio_rustls::server::TlsStream;
use tokio_util::codec::Framed;

use ucs_crypto::auth::{generate_challenge, verify_challenge};

use ucs_protocol::{ClientPacket, Packet, RelayCodec, RelayPacket};
use ucs_transport::tls::server_channel_binding;

use super::AccessControl;

const AUTH_TIMEOUT: Duration = Duration::from_secs(10);

type Transport = Framed<TlsStream<TcpStream>, RelayCodec>;

pub struct AuthenticatedIdentity {
    pub address: String,
    pub public_key: [u8; 32],
}

pub async fn authenticate(
    transport: &mut Transport,
    access: &AccessControl,
) -> Result<AuthenticatedIdentity> {
    timeout(AUTH_TIMEOUT, perform_authentication(transport, access)).await?
}

async fn perform_authentication(
    transport: &mut Transport,
    access: &AccessControl,
) -> Result<AuthenticatedIdentity> {
    let first = transport
        .next()
        .await
        .ok_or_else(|| anyhow::anyhow!("Client disconnected before authentication"))??;

    let ClientPacket::Hello {
        address,
        public_key,
    } = first.body
    else {
        bail!("Expected Hello packet");
    };

    if !valid_address(&address) {
        reject(transport, 400, "Invalid address").await?;

        bail!("Invalid client address");
    }

    let challenge = generate_challenge();

    transport
        .send(Packet::new(RelayPacket::AuthChallenge { challenge }))
        .await?;

    let response = transport
        .next()
        .await
        .ok_or_else(|| anyhow::anyhow!("Client disconnected during authentication"))??;

    let ClientPacket::Authenticate { signature } = response.body else {
        bail!("Expected Authenticate packet");
    };

    let signature: [u8; 64] = match signature.try_into() {
        Ok(signature) => signature,

        Err(_) => {
            reject(transport, 401, "Authentication failed").await?;

            bail!("Invalid signature length");
        }
    };

    let channel_binding = server_channel_binding(transport.get_ref())?;

    if verify_challenge(
        &address,
        &public_key,
        &challenge,
        &channel_binding,
        &signature,
    )
    .is_err()
    {
        reject(transport, 401, "Authentication failed").await?;

        bail!("Signature verification failed");
    }

    if !access.permits_identity(&address, &public_key) {
        reject(transport, 403, "Identity is not authorized").await?;

        bail!("Reserved identity rejected");
    }

    ensure!(valid_address(&address), "Invalid authenticated address");

    Ok(AuthenticatedIdentity {
        address,
        public_key,
    })
}

async fn reject(transport: &mut Transport, code: u16, message: &str) -> Result<()> {
    transport
        .send(Packet::new(RelayPacket::Error {
            code,
            message: message.to_owned(),
        }))
        .await?;

    Ok(())
}

fn valid_address(address: &str) -> bool {
    !address.is_empty()
        && address.len() <= 253
        && address.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}
