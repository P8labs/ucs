use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};

use rand_core::{OsRng, RngCore};

use zeroize::Zeroizing;

use super::{
    error::{KeyProtectionError, KeyProtectionResult},
    kdf::{SALT_SIZE, derive_key},
};

use crate::encryption::{STORAGE_KEY_SIZE, StorageKey};

const MAGIC: &[u8; 8] = b"UCSSTKEY";

const DOMAIN: &[u8] = b"UCS-STORAGE-KEY-PROTECTION";

pub const KEY_FORMAT_VERSION: u8 = 1;

const NONCE_SIZE: usize = 24;
const TAG_SIZE: usize = 16;

const VERSION_OFFSET: usize = MAGIC.len();

const SALT_OFFSET: usize = VERSION_OFFSET + 1;

const NONCE_OFFSET: usize = SALT_OFFSET + SALT_SIZE;

const HEADER_SIZE: usize = NONCE_OFFSET + NONCE_SIZE;

pub const ENCRYPTED_KEY_SIZE: usize = HEADER_SIZE + STORAGE_KEY_SIZE + TAG_SIZE;

fn associated_data(header: &[u8]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(DOMAIN.len() + header.len());

    aad.extend_from_slice(DOMAIN);
    aad.extend_from_slice(header);

    aad
}

pub fn protect_key(
    key: &StorageKey,
    secret: &[u8],
) -> KeyProtectionResult<[u8; ENCRYPTED_KEY_SIZE]> {
    let mut salt = [0u8; SALT_SIZE];
    let mut nonce = [0u8; NONCE_SIZE];

    OsRng
        .try_fill_bytes(&mut salt)
        .map_err(|_| KeyProtectionError::RandomGenerationFailed)?;

    OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| KeyProtectionError::RandomGenerationFailed)?;

    let derived_key = derive_key(secret, &salt)?;

    let cipher = XChaCha20Poly1305::new_from_slice(&derived_key[..])
        .map_err(|_| KeyProtectionError::EncryptionFailed)?;

    let mut record = [0u8; ENCRYPTED_KEY_SIZE];

    record[..MAGIC.len()].copy_from_slice(MAGIC);

    record[VERSION_OFFSET] = KEY_FORMAT_VERSION;

    record[SALT_OFFSET..NONCE_OFFSET].copy_from_slice(&salt);

    record[NONCE_OFFSET..HEADER_SIZE].copy_from_slice(&nonce);

    let aad = associated_data(&record[..HEADER_SIZE]);

    let encrypted = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: key.as_bytes(),
                aad: &aad,
            },
        )
        .map_err(|_| KeyProtectionError::EncryptionFailed)?;

    if encrypted.len() != STORAGE_KEY_SIZE + TAG_SIZE {
        return Err(KeyProtectionError::EncryptionFailed);
    }

    record[HEADER_SIZE..].copy_from_slice(&encrypted);

    Ok(record)
}

pub fn unlock_key(record: &[u8], secret: &[u8]) -> KeyProtectionResult<StorageKey> {
    if record.len() != ENCRYPTED_KEY_SIZE {
        return Err(KeyProtectionError::InvalidFormat);
    }

    if &record[..MAGIC.len()] != MAGIC {
        return Err(KeyProtectionError::InvalidFormat);
    }

    if record[VERSION_OFFSET] != KEY_FORMAT_VERSION {
        return Err(KeyProtectionError::UnsupportedVersion);
    }

    let salt: &[u8; SALT_SIZE] = record[SALT_OFFSET..NONCE_OFFSET]
        .try_into()
        .map_err(|_| KeyProtectionError::InvalidFormat)?;

    let nonce = &record[NONCE_OFFSET..HEADER_SIZE];

    let encrypted = &record[HEADER_SIZE..];

    let derived_key = derive_key(secret, salt)?;

    let cipher = XChaCha20Poly1305::new_from_slice(&derived_key[..])
        .map_err(|_| KeyProtectionError::KeyDerivationFailed)?;

    let aad = associated_data(&record[..HEADER_SIZE]);

    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: encrypted,
                    aad: &aad,
                },
            )
            .map_err(|_| KeyProtectionError::AuthenticationFailed)?,
    );

    StorageKey::from_bytes(&plaintext[..]).map_err(|_| KeyProtectionError::InvalidFormat)
}
