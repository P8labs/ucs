use tokio::net::TcpStream;

use tokio_rustls::{client::TlsStream as ClientTlsStream, server::TlsStream as ServerTlsStream};

use crate::TransportResult;

pub const CHANNEL_BINDING_SIZE: usize = 32;

pub type ChannelBinding = [u8; CHANNEL_BINDING_SIZE];

const EXPORTER_LABEL: &[u8] = b"EXPORTER-Channel-Binding";

pub fn client_channel_binding(
    stream: &ClientTlsStream<TcpStream>,
) -> TransportResult<ChannelBinding> {
    let (_, connection) = stream.get_ref();

    let binding = connection.export_keying_material(
        [0u8; CHANNEL_BINDING_SIZE],
        EXPORTER_LABEL,
        Some(b""),
    )?;

    Ok(binding)
}

pub fn server_channel_binding(
    stream: &ServerTlsStream<TcpStream>,
) -> TransportResult<ChannelBinding> {
    let (_, connection) = stream.get_ref();

    let binding = connection.export_keying_material(
        [0u8; CHANNEL_BINDING_SIZE],
        EXPORTER_LABEL,
        Some(b""),
    )?;

    Ok(binding)
}
