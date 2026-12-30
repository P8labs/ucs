use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("Identity requires a passphrase")]
    PassphraseRequired,

    #[error("Identity uses the legacy unencrypted format")]
    LegacyIdentity,

    #[error("Unrecognized identity storage format")]
    UnknownIdentityFormat,

    #[error("Invalid encrypted identity format")]
    InvalidEncryptedIdentity,

    #[error("Unsupported encrypted identity version: {0}")]
    UnsupportedIdentityVersion(u8),

    #[error("Passphrase must not be empty")]
    EmptyPassphrase,

    #[error("Passphrase exceeds the maximum supported size")]
    PassphraseTooLong,

    #[error("Identity key derivation failed")]
    KeyDerivationFailed,

    #[error("Identity encryption failed")]
    EncryptionFailed,

    #[error("Incorrect passphrase or corrupted identity")]
    DecryptionFailed,

    #[error("Identity already exists")]
    IdentityAlreadyExists,

    #[error("Unable to allocate temporary identity file")]
    TemporaryFileUnavailable,

    #[error("Unable to generate secure randomness")]
    RandomnessUnavailable,

    #[error("Unsafe identity directory")]
    UnsafeIdentityDirectory,

    #[error("Unsafe identity file")]
    UnsafeIdentityFile,

    #[error("Invalid identity file permissions")]
    InvalidFilePermissions,

    #[error("Invalid identity file ownership")]
    InvalidFileOwnership,

    #[error("Identity file has multiple hard links")]
    InvalidLinkCount,

    #[error("Secure identity storage is unsupported on this platform")]
    UnsupportedPlatform,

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
