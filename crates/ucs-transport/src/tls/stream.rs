use std::time::Duration;

use rustls::{NamedGroup, ProtocolVersion, pki_types::ServerName};

use tokio::{net::TcpStream, time::timeout};

use tokio_rustls::{
    TlsAcceptor, TlsConnector, client::TlsStream as ClientTlsStream,
    server::TlsStream as ServerTlsStream,
};

use crate::{TransportError, TransportResult};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

fn validate_negotiation(
    version: Option<ProtocolVersion>,
    group: Option<NamedGroup>,
) -> TransportResult<()> {
    if version != Some(ProtocolVersion::TLSv1_3) {
        return Err(TransportError::InvalidProtocolVersion);
    }

    if group != Some(NamedGroup::X25519MLKEM768) {
        return Err(TransportError::InvalidKeyExchange);
    }

    Ok(())
}

pub async fn accept_tls(
    acceptor: &TlsAcceptor,
    stream: TcpStream,
) -> TransportResult<ServerTlsStream<TcpStream>> {
    stream.set_nodelay(true)?;

    let stream = timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream))
        .await
        .map_err(|_| TransportError::HandshakeTimeout)??;

    let (_, connection) = stream.get_ref();

    validate_negotiation(
        connection.protocol_version(),
        connection
            .negotiated_key_exchange_group()
            .map(|group| group.name()),
    )?;

    Ok(stream)
}

pub async fn connect_tls(
    connector: &TlsConnector,
    server_name: &str,
    stream: TcpStream,
) -> TransportResult<ClientTlsStream<TcpStream>> {
    stream.set_nodelay(true)?;

    let server_name = ServerName::try_from(server_name.to_owned())
        .map_err(|_| TransportError::InvalidServerName)?;

    let stream = timeout(HANDSHAKE_TIMEOUT, connector.connect(server_name, stream))
        .await
        .map_err(|_| TransportError::HandshakeTimeout)??;

    let (_, connection) = stream.get_ref();

    validate_negotiation(
        connection.protocol_version(),
        connection
            .negotiated_key_exchange_group()
            .map(|group| group.name()),
    )?;

    Ok(stream)
}
