use crate::{CryptoError, CryptoResult};

use super::kdf::SALT_SIZE;

pub const MAGIC: [u8; 8] = *b"UCSKEY\0\0";

pub const FORMAT_VERSION: u8 = 1;

pub const NONCE_SIZE: usize = 24;
pub const TAG_SIZE: usize = 16;

pub const HEADER_SIZE: usize = MAGIC.len() + 1 + SALT_SIZE + NONCE_SIZE;

pub const CIPHERTEXT_SIZE: usize = 32;

pub const ENCRYPTED_IDENTITY_SIZE: usize = HEADER_SIZE + CIPHERTEXT_SIZE + TAG_SIZE;

pub(super) struct IdentityHeader {
    pub salt: [u8; SALT_SIZE],
    pub nonce: [u8; NONCE_SIZE],
}

impl IdentityHeader {
    pub fn encode(&self) -> [u8; HEADER_SIZE] {
        let mut bytes = [0u8; HEADER_SIZE];

        bytes[..8].copy_from_slice(&MAGIC);

        bytes[8] = FORMAT_VERSION;

        bytes[9..25].copy_from_slice(&self.salt);

        bytes[25..49].copy_from_slice(&self.nonce);

        bytes
    }

    pub fn decode(bytes: &[u8]) -> CryptoResult<Self> {
        if bytes.len() < 9 {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        if bytes[..8] != MAGIC {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        if bytes[8] != FORMAT_VERSION {
            return Err(CryptoError::UnsupportedIdentityVersion(bytes[8]));
        }

        if bytes.len() != ENCRYPTED_IDENTITY_SIZE {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        let mut salt = [0u8; SALT_SIZE];

        salt.copy_from_slice(&bytes[9..25]);

        let mut nonce = [0u8; NONCE_SIZE];

        nonce.copy_from_slice(&bytes[25..49]);

        Ok(Self { salt, nonce })
    }
}

pub fn is_encrypted_identity(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}
