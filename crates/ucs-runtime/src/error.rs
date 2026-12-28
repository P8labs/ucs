use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("Manifest parsing failed: {0}")]
    ManifestParse(#[from] toml::de::Error),

    #[error("Invalid plugin manifest: {0}")]
    InvalidManifest(String),

    #[error("Invalid plugin entrypoint")]
    InvalidEntrypoint,

    #[error("Plugin is not ready")]
    NotReady,

    #[error("Too many pending commands")]
    TooManyPendingCommands,

    #[error("Command timed out")]
    CommandTimeout,

    #[error("Command is reserved for the connection handler")]
    ReservedCommand,

    #[error("Unexpected command response")]
    UnexpectedResponse,

    #[error("Plugin rejected command with error code {code}")]
    CommandRejected { code: i32 },

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Transport error: {0}")]
    Transport(#[from] tonic::transport::Error),

    #[error("gRPC error: {0}")]
    Grpc(#[from] tonic::Status),

    #[error("Socket already exists")]
    SocketAlreadyExists,

    #[error("Invalid socket directory")]
    InvalidSocketDirectory,

    #[error("Connection timed out")]
    Timeout,

    #[error("Plugin disconnected")]
    Disconnected,

    #[error("Protocol violation: {0}")]
    Protocol(String),
}

pub type RuntimeResult<T> = Result<T, RuntimeError>;
