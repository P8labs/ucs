use std::io;
use thiserror::Error;
use ucs_protocol::ProtocolError;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("Cryptographic error: {0}")]
    Crypto(#[from] ucs_crypto::CryptoError),

    #[error("Unexpected authentication response")]
    AuthenticationProtocol,
    #[error("Secure transport error: {0}")]
    Transport(#[from] ucs_transport::TransportError),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Protocol error: {0}")]
    Protocol(#[from] ProtocolError),

    #[error("Relay error ({code}): {message}")]
    Relay { code: u16, message: String },

    #[error("Connection closed")]
    Disconnected,

    #[error("Connection timed out")]
    Timeout,

    #[error("Unexpected relay response")]
    UnexpectedResponse,
}

pub type ClientResult<T> = Result<T, ClientError>;
