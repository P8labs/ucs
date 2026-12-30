use std::time::Duration;

use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};

use tokio::{
    net::{TcpStream, ToSocketAddrs},
    time::timeout,
};

use tokio_rustls::client::TlsStream;
use tokio_util::codec::Framed;

use ucs_crypto::{Identity, auth::sign_challenge};
use ucs_protocol::{ClientCodec, ClientPacket, Packet, RelayPacket};

use ucs_transport::tls::{client_channel_binding, client_connector, connect_tls};
use uuid::Uuid;

use crate::{
    ClientConfig,
    error::{ClientError, ClientResult},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

type Transport = Framed<TlsStream<TcpStream>, ClientCodec>;
pub struct Client {
    address: String,
    transport: Transport,
}

pub struct ClientSender {
    writer: SplitSink<Transport, Packet<ClientPacket>>,
}

pub struct ClientReceiver {
    reader: SplitStream<Transport>,
}

impl Client {
    pub async fn connect(
        relay: impl ToSocketAddrs,
        address: impl Into<String>,
        identity: &Identity,
        config: &ClientConfig,
    ) -> ClientResult<Self> {
        let address = address.into().to_ascii_lowercase();

        let connector = client_connector(&config.ca_certificate)?;

        let stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(relay))
            .await
            .map_err(|_| ClientError::Timeout)??;

        let stream = connect_tls(&connector, &config.server_name, stream).await?;
        let channel_binding = client_channel_binding(&stream)?;

        let mut transport = Framed::new(stream, ClientCodec::new());

        timeout(
            WRITE_TIMEOUT,
            transport.send(Packet::new(ClientPacket::Hello {
                address: address.clone(),
                public_key: identity.public_key(),
            })),
        )
        .await
        .map_err(|_| ClientError::Timeout)??;

        let response = timeout(CONNECT_TIMEOUT, transport.next())
            .await
            .map_err(|_| ClientError::Timeout)?
            .ok_or(ClientError::Disconnected)??;

        let challenge = match response.body {
            RelayPacket::AuthChallenge { challenge } => challenge,

            RelayPacket::Error { code, message } => {
                return Err(ClientError::Relay { code, message });
            }

            _ => {
                return Err(ClientError::AuthenticationProtocol);
            }
        };

        let signature = sign_challenge(identity, &address, &challenge, &channel_binding);
        timeout(
            WRITE_TIMEOUT,
            transport.send(Packet::new(ClientPacket::Authenticate {
                signature: signature.to_vec(),
            })),
        )
        .await
        .map_err(|_| ClientError::Timeout)??;

        let response = timeout(CONNECT_TIMEOUT, transport.next())
            .await
            .map_err(|_| ClientError::Timeout)?
            .ok_or(ClientError::Disconnected)??;

        match response.body {
            RelayPacket::Welcome {
                address: accepted_address,
                ..
            } if accepted_address == address => Ok(Self { address, transport }),

            RelayPacket::Error { code, message } => Err(ClientError::Relay { code, message }),

            _ => Err(ClientError::AuthenticationProtocol),
        }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn split(self) -> (ClientSender, ClientReceiver) {
        let (writer, reader) = self.transport.split();

        (ClientSender { writer }, ClientReceiver { reader })
    }
}

impl ClientSender {
    pub async fn send(&mut self, packet: ClientPacket) -> ClientResult<()> {
        timeout(WRITE_TIMEOUT, self.writer.send(Packet::new(packet)))
            .await
            .map_err(|_| ClientError::Timeout)??;

        Ok(())
    }

    pub async fn request(&mut self, address: impl Into<String>) -> ClientResult<()> {
        self.send(ClientPacket::Connect {
            address: address.into().to_ascii_lowercase(),
        })
        .await
    }

    pub async fn accept(&mut self, request_id: Uuid) -> ClientResult<()> {
        self.send(ClientPacket::Accept { request_id }).await
    }

    pub async fn reject(&mut self, request_id: Uuid) -> ClientResult<()> {
        self.send(ClientPacket::Reject { request_id }).await
    }

    pub async fn send_data(&mut self, session_id: Uuid, payload: Vec<u8>) -> ClientResult<()> {
        self.send(ClientPacket::Data {
            session_id,
            payload,
        })
        .await
    }

    pub async fn disconnect(&mut self, session_id: Uuid) -> ClientResult<()> {
        self.send(ClientPacket::Disconnect { session_id }).await
    }

    pub async fn ping(&mut self, nonce: u64) -> ClientResult<()> {
        self.send(ClientPacket::Ping { nonce }).await
    }
}

impl ClientReceiver {
    pub async fn recv(&mut self) -> ClientResult<RelayPacket> {
        let packet = self
            .reader
            .next()
            .await
            .ok_or(ClientError::Disconnected)??;

        Ok(packet.body)
    }
}
