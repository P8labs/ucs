use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EncryptionError {
    #[error("Invalid storage encryption key")]
    InvalidKey,

    #[error("Invalid encryption context")]
    InvalidContext,

    #[error("Invalid encrypted record")]
    InvalidRecord,

    #[error("Unsupported encrypted record version")]
    UnsupportedVersion,

    #[error("Record exceeds encryption size limit")]
    RecordTooLarge,

    #[error("Cryptographic random generation failed")]
    RandomGenerationFailed,

    #[error("Storage encryption failed")]
    EncryptionFailed,

    #[error("Storage record authentication failed")]
    AuthenticationFailed,
}

pub type EncryptionResult<T> = Result<T, EncryptionError>;
