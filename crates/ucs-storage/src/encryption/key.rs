use std::fmt;

use rand_core::{OsRng, RngCore};
use zeroize::Zeroizing;

use super::error::{EncryptionError, EncryptionResult};

pub const STORAGE_KEY_SIZE: usize = 32;

pub struct StorageKey {
    bytes: Zeroizing<[u8; STORAGE_KEY_SIZE]>,
}

impl StorageKey {
    pub fn generate() -> EncryptionResult<Self> {
        let mut bytes = Zeroizing::new([0u8; STORAGE_KEY_SIZE]);

        OsRng
            .try_fill_bytes(&mut bytes[..])
            .map_err(|_| EncryptionError::RandomGenerationFailed)?;

        Ok(Self { bytes })
    }

    pub fn from_bytes(bytes: &[u8]) -> EncryptionResult<Self> {
        if bytes.len() != STORAGE_KEY_SIZE {
            return Err(EncryptionError::InvalidKey);
        }

        let mut key = Zeroizing::new([0u8; STORAGE_KEY_SIZE]);

        key.copy_from_slice(bytes);

        Ok(Self { bytes: key })
    }

    pub(super) fn as_bytes(&self) -> &[u8; STORAGE_KEY_SIZE] {
        &self.bytes
    }
}

impl fmt::Debug for StorageKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StorageKey([REDACTED])")
    }
}
