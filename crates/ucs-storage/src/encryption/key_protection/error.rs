use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum KeyProtectionError {
    #[error("Invalid unlock secret")]
    InvalidUnlockSecret,

    #[error("Invalid encrypted storage key format")]
    InvalidFormat,

    #[error("Unsupported storage key format version")]
    UnsupportedVersion,

    #[error("Cryptographic random generation failed")]
    RandomGenerationFailed,

    #[error("Storage key derivation failed")]
    KeyDerivationFailed,

    #[error("Storage key encryption failed")]
    EncryptionFailed,

    #[error("Incorrect unlock secret or damaged storage key")]
    AuthenticationFailed,
}

pub type KeyProtectionResult<T> = Result<T, KeyProtectionError>;
