mod cipher;
mod context;
mod error;
mod key;
pub mod key_protection;
#[cfg(target_os = "linux")]
pub mod key_store;
#[cfg(test)]
mod tests;

pub use cipher::{
    MAX_PLAINTEXT_SIZE, NONCE_SIZE, RECORD_OVERHEAD, RECORD_VERSION, StorageCipher, TAG_SIZE,
};

pub use context::EncryptionContext;

pub use error::{EncryptionError, EncryptionResult};

pub use key::{STORAGE_KEY_SIZE, StorageKey};
