use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Database integrity check failed")]
    IntegrityCheckFailed,

    #[error("Invalid UCS identity address")]
    InvalidAddress,

    #[error("Invalid Ed25519 public key")]
    InvalidPublicKey,

    #[error("Invalid stored identity record")]
    InvalidIdentityRecord,

    #[error("System clock is invalid")]
    InvalidSystemTime,

    #[error("Database operation failed: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Storage I/O operation failed: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid database path")]
    InvalidDatabasePath,

    #[error("Unsupported database schema version: {0}")]
    UnsupportedSchemaVersion(i64),

    #[error("Invalid database schema")]
    InvalidSchema,
}

pub type StorageResult<T> = Result<T, StorageError>;
