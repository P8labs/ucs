use super::*;

use crate::encryption::{EncryptionContext, StorageCipher, StorageKey};

const SECRET: &[u8] = b"test-only-unlock-secret";

const WRONG_SECRET: &[u8] = b"incorrect-test-secret";

#[test]
fn protected_key_roundtrip() {
    let key = StorageKey::generate().unwrap();

    let protected = protect_key(&key, SECRET).unwrap();

    let unlocked = unlock_key(&protected, SECRET).unwrap();

    assert_eq!(key.as_bytes(), unlocked.as_bytes(),);
}

#[test]
fn encrypted_key_has_fixed_size() {
    let key = StorageKey::generate().unwrap();

    let protected = protect_key(&key, SECRET).unwrap();

    assert_eq!(protected.len(), 97);
    assert_eq!(&protected[..8], b"UCSSTKEY");

    assert_eq!(protected[8], KEY_FORMAT_VERSION,);
}

#[test]
fn wrong_unlock_secret_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let protected = protect_key(&key, SECRET).unwrap();

    assert!(matches!(
        unlock_key(&protected, WRONG_SECRET),
        Err(KeyProtectionError::AuthenticationFailed)
    ));
}

#[test]
fn repeated_protection_produces_different_records() {
    let key = StorageKey::generate().unwrap();

    let first = protect_key(&key, SECRET).unwrap();

    let second = protect_key(&key, SECRET).unwrap();

    assert_ne!(first, second);

    assert_ne!(&first[9..25], &second[9..25],);

    assert_ne!(&first[25..49], &second[25..49],);
}

#[test]
fn modified_ciphertext_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let mut protected = protect_key(&key, SECRET).unwrap();

    protected[49] ^= 1;

    assert!(matches!(
        unlock_key(&protected, SECRET),
        Err(KeyProtectionError::AuthenticationFailed)
    ));
}

#[test]
fn modified_salt_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let mut protected = protect_key(&key, SECRET).unwrap();

    protected[9] ^= 1;

    assert!(matches!(
        unlock_key(&protected, SECRET),
        Err(KeyProtectionError::AuthenticationFailed)
    ));
}

#[test]
fn modified_nonce_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let mut protected = protect_key(&key, SECRET).unwrap();

    protected[25] ^= 1;

    assert!(matches!(
        unlock_key(&protected, SECRET),
        Err(KeyProtectionError::AuthenticationFailed)
    ));
}

#[test]
fn modified_magic_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let mut protected = protect_key(&key, SECRET).unwrap();

    protected[0] ^= 1;

    assert!(matches!(
        unlock_key(&protected, SECRET),
        Err(KeyProtectionError::InvalidFormat)
    ));
}

#[test]
fn unsupported_version_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let mut protected = protect_key(&key, SECRET).unwrap();

    protected[8] = 255;

    assert!(matches!(
        unlock_key(&protected, SECRET),
        Err(KeyProtectionError::UnsupportedVersion)
    ));
}

#[test]
fn truncated_key_records_are_rejected() {
    let key = StorageKey::generate().unwrap();

    let protected = protect_key(&key, SECRET).unwrap();

    for length in 0..protected.len() {
        assert!(matches!(
            unlock_key(&protected[..length], SECRET,),
            Err(KeyProtectionError::InvalidFormat)
        ));
    }
}

#[test]
fn oversized_key_record_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let mut protected = protect_key(&key, SECRET).unwrap().to_vec();

    protected.push(0);

    assert!(matches!(
        unlock_key(&protected, SECRET),
        Err(KeyProtectionError::InvalidFormat)
    ));
}

#[test]
fn short_unlock_secret_is_rejected() {
    let key = StorageKey::generate().unwrap();

    for secret in [b"".as_slice(), b"short".as_slice()] {
        assert!(matches!(
            protect_key(&key, secret),
            Err(KeyProtectionError::InvalidUnlockSecret)
        ));
    }
}

#[test]
fn oversized_unlock_secret_is_rejected() {
    let key = StorageKey::generate().unwrap();

    let secret = vec![0u8; MAX_UNLOCK_SECRET_SIZE + 1];

    assert!(matches!(
        protect_key(&key, &secret),
        Err(KeyProtectionError::InvalidUnlockSecret)
    ));
}

#[test]
fn binary_unlock_secret_is_supported() {
    let key = StorageKey::generate().unwrap();

    // Fixed binary credential for testing only.
    let secret = [0xa5u8; 32];

    let protected = protect_key(&key, &secret).unwrap();

    let unlocked = unlock_key(&protected, &secret).unwrap();

    assert_eq!(key.as_bytes(), unlocked.as_bytes(),);
}

#[test]
fn restored_key_decrypts_existing_storage_records() {
    let key = StorageKey::generate().unwrap();

    let protected = protect_key(&key, SECRET).unwrap();

    let cipher = StorageCipher::new(key);

    let context = EncryptionContext::new("accounts", b"persistent-account").unwrap();

    let encrypted = cipher
        .encrypt(&context, b"Persistent account metadata")
        .unwrap();

    drop(cipher);

    let restored_key = unlock_key(&protected, SECRET).unwrap();

    let restored_cipher = StorageCipher::new(restored_key);

    let plaintext = restored_cipher.decrypt(&context, &encrypted).unwrap();

    assert_eq!(plaintext.as_slice(), b"Persistent account metadata",);
}

#[test]
fn changing_unlock_secret_preserves_storage_key() {
    let key = StorageKey::generate().unwrap();

    let protected = protect_key(&key, SECRET).unwrap();

    let unlocked = unlock_key(&protected, SECRET).unwrap();

    let new_secret = b"replacement-unlock-secret";

    let reprotected = protect_key(&unlocked, new_secret).unwrap();

    let restored = unlock_key(&reprotected, new_secret).unwrap();

    assert_eq!(key.as_bytes(), restored.as_bytes(),);

    assert!(matches!(
        unlock_key(&reprotected, SECRET),
        Err(KeyProtectionError::AuthenticationFailed)
    ));
}
