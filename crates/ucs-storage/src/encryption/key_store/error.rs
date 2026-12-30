use thiserror::Error;

use crate::encryption::{EncryptionError, key_protection::KeyProtectionError};

#[derive(Debug, Error)]
pub enum KeyStoreError {
    #[error("Storage key I/O operation failed")]
    Io(#[from] std::io::Error),

    #[error("Storage key filesystem operation failed")]
    Filesystem(#[from] rustix::io::Errno),

    #[error("Invalid storage key directory")]
    InvalidDirectory,

    #[error("Invalid storage key file")]
    InvalidFile,

    #[error("Storage key already exists")]
    AlreadyExists,

    #[error("Storage key does not exist")]
    NotFound,

    #[error("Storage key generation failed")]
    Generation(#[from] EncryptionError),

    #[error("Storage key protection failed")]
    Protection(#[from] KeyProtectionError),

    #[error("Cryptographic random generation failed")]
    RandomGenerationFailed,
}

pub type KeyStoreResult<T> = Result<T, KeyStoreError>;
