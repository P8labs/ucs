use std::sync::Arc;

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};

use rand_core::{OsRng, RngCore};

use zeroize::Zeroizing;

use super::{
    context::EncryptionContext,
    error::{EncryptionError, EncryptionResult},
    key::StorageKey,
};

pub const RECORD_VERSION: u8 = 1;

pub const NONCE_SIZE: usize = 24;
pub const TAG_SIZE: usize = 16;

pub const RECORD_OVERHEAD: usize = 1 + NONCE_SIZE + TAG_SIZE;

pub const MAX_PLAINTEXT_SIZE: usize = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct StorageCipher {
    key: Arc<StorageKey>,
}

impl StorageCipher {
    pub fn new(key: StorageKey) -> Self {
        Self { key: Arc::new(key) }
    }

    pub fn encrypt(
        &self,
        context: &EncryptionContext<'_>,
        plaintext: &[u8],
    ) -> EncryptionResult<Vec<u8>> {
        if plaintext.len() > MAX_PLAINTEXT_SIZE {
            return Err(EncryptionError::RecordTooLarge);
        }

        let mut nonce = [0u8; NONCE_SIZE];

        OsRng
            .try_fill_bytes(&mut nonce)
            .map_err(|_| EncryptionError::RandomGenerationFailed)?;

        let cipher = XChaCha20Poly1305::new_from_slice(self.key.as_bytes())
            .map_err(|_| EncryptionError::InvalidKey)?;

        let aad = context.encode(RECORD_VERSION);

        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| EncryptionError::EncryptionFailed)?;

        let mut record = Vec::with_capacity(1 + NONCE_SIZE + ciphertext.len());

        record.push(RECORD_VERSION);

        record.extend_from_slice(&nonce);

        record.extend_from_slice(&ciphertext);

        Ok(record)
    }

    pub fn decrypt(
        &self,
        context: &EncryptionContext<'_>,
        record: &[u8],
    ) -> EncryptionResult<Zeroizing<Vec<u8>>> {
        if record.len() < RECORD_OVERHEAD {
            return Err(EncryptionError::InvalidRecord);
        }

        if record.len() > MAX_PLAINTEXT_SIZE + RECORD_OVERHEAD {
            return Err(EncryptionError::RecordTooLarge);
        }

        let version = record[0];

        if version != RECORD_VERSION {
            return Err(EncryptionError::UnsupportedVersion);
        }

        let nonce = &record[1..1 + NONCE_SIZE];

        let ciphertext = &record[1 + NONCE_SIZE..];

        let cipher = XChaCha20Poly1305::new_from_slice(self.key.as_bytes())
            .map_err(|_| EncryptionError::InvalidKey)?;

        let aad = context.encode(version);

        let plaintext = cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| EncryptionError::AuthenticationFailed)?;

        Ok(Zeroizing::new(plaintext))
    }
}
