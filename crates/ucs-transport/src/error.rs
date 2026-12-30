use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("Required hybrid key exchange was not negotiated")]
    InvalidKeyExchange,

    #[error("Required TLS protocol version was not negotiated")]
    InvalidProtocolVersion,
    #[error("Transport I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("TLS error: {0}")]
    Tls(#[from] rustls::Error),

    #[error("No certificates found")]
    MissingCertificates,

    #[error("No private key found")]
    MissingPrivateKey,

    #[error("Invalid TLS server name")]
    InvalidServerName,

    #[error("TLS handshake timed out")]
    HandshakeTimeout,
}

pub type TransportResult<T> = Result<T, TransportError>;
