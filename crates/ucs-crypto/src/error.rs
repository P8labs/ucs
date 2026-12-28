use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Invalid identity key")]
    InvalidIdentity,

    #[error("Invalid public key")]
    InvalidPublicKey,

    #[error("Invalid signature")]
    InvalidSignature,

    #[error("Signature verification failed")]
    VerificationFailed,

    #[error("Application data directory unavailable")]
    StorageUnavailable,

    #[error("Invalid identity address")]
    InvalidAddress,
}

pub type CryptoResult<T> = Result<T, CryptoError>;
