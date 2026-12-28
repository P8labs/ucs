use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Failed to encode packet: {0}")]
    Encode(String),

    #[error("Failed to decode packet: {0}")]
    Decode(String),

    #[error("Unsupported protocol version: {0}")]
    UnsupportedVersion(u8),

    #[error("Packet exceeds maximum size")]
    PacketTooLarge,
}
