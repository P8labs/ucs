use super::*;

const RECORD_ID: &[u8] = b"test-account-id";

fn new_cipher() -> StorageCipher {
    StorageCipher::new(StorageKey::generate().unwrap())
}

fn context() -> EncryptionContext<'static> {
    EncryptionContext::new("accounts", RECORD_ID).unwrap()
}

#[test]
fn encryption_roundtrip() {
    let cipher = new_cipher();
    let context = context();

    let plaintext = b"Personal account metadata";

    let encrypted = cipher.encrypt(&context, plaintext).unwrap();

    let decrypted = cipher.decrypt(&context, &encrypted).unwrap();

    assert_eq!(decrypted.as_slice(), plaintext,);
}

#[test]
fn record_has_expected_overhead() {
    let cipher = new_cipher();

    let plaintext = b"hello";

    let encrypted = cipher.encrypt(&context(), plaintext).unwrap();

    assert_eq!(encrypted.len(), plaintext.len() + RECORD_OVERHEAD,);

    assert_eq!(encrypted[0], RECORD_VERSION);
}

#[test]
fn encrypting_twice_uses_different_nonces() {
    let cipher = new_cipher();
    let context = context();

    let first = cipher.encrypt(&context, b"same plaintext").unwrap();

    let second = cipher.encrypt(&context, b"same plaintext").unwrap();

    assert_ne!(&first[1..1 + NONCE_SIZE], &second[1..1 + NONCE_SIZE],);

    assert_ne!(first, second);
}

#[test]
fn wrong_key_is_rejected() {
    let first = new_cipher();
    let second = new_cipher();

    let encrypted = first.encrypt(&context(), b"secret").unwrap();

    assert!(matches!(
        second.decrypt(&context(), &encrypted),
        Err(EncryptionError::AuthenticationFailed)
    ));
}

#[test]
fn modified_ciphertext_is_rejected() {
    let cipher = new_cipher();

    let mut encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    let last = encrypted.len() - 1;

    encrypted[last] ^= 1;

    assert!(matches!(
        cipher.decrypt(&context(), &encrypted),
        Err(EncryptionError::AuthenticationFailed)
    ));
}

#[test]
fn modified_nonce_is_rejected() {
    let cipher = new_cipher();

    let mut encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    encrypted[1] ^= 1;

    assert!(matches!(
        cipher.decrypt(&context(), &encrypted),
        Err(EncryptionError::AuthenticationFailed)
    ));
}

#[test]
fn different_record_identifier_is_rejected() {
    let cipher = new_cipher();

    let encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    let other_context = EncryptionContext::new("accounts", b"another-account").unwrap();

    assert!(matches!(
        cipher.decrypt(&other_context, &encrypted,),
        Err(EncryptionError::AuthenticationFailed)
    ));
}

#[test]
fn different_namespace_is_rejected() {
    let cipher = new_cipher();

    let encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    let other_context = EncryptionContext::new("message_events", RECORD_ID).unwrap();

    assert!(matches!(
        cipher.decrypt(&other_context, &encrypted,),
        Err(EncryptionError::AuthenticationFailed)
    ));
}

#[test]
fn truncated_record_is_rejected() {
    let cipher = new_cipher();

    let encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    for length in 0..encrypted.len() {
        assert!(cipher.decrypt(&context(), &encrypted[..length],).is_err());
    }
}

#[test]
fn unsupported_version_is_rejected() {
    let cipher = new_cipher();

    let mut encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    encrypted[0] = 255;

    assert!(matches!(
        cipher.decrypt(&context(), &encrypted),
        Err(EncryptionError::UnsupportedVersion)
    ));
}

#[test]
fn empty_plaintext_roundtrip() {
    let cipher = new_cipher();

    let encrypted = cipher.encrypt(&context(), b"").unwrap();

    assert_eq!(encrypted.len(), RECORD_OVERHEAD,);

    let decrypted = cipher.decrypt(&context(), &encrypted).unwrap();

    assert!(decrypted.is_empty());
}

#[test]
fn oversized_plaintext_is_rejected() {
    let cipher = new_cipher();

    let plaintext = vec![0u8; MAX_PLAINTEXT_SIZE + 1];

    assert!(matches!(
        cipher.encrypt(&context(), &plaintext),
        Err(EncryptionError::RecordTooLarge)
    ));
}

#[test]
fn oversized_encrypted_record_is_rejected() {
    let cipher = new_cipher();

    let record = vec![0u8; MAX_PLAINTEXT_SIZE + RECORD_OVERHEAD + 1];

    assert!(matches!(
        cipher.decrypt(&context(), &record),
        Err(EncryptionError::RecordTooLarge)
    ));
}

#[test]
fn invalid_key_sizes_are_rejected() {
    for size in [0, 16, 31, 33, 64] {
        let bytes = vec![0u8; size];

        assert!(matches!(
            StorageKey::from_bytes(&bytes),
            Err(EncryptionError::InvalidKey)
        ));
    }
}

#[test]
fn invalid_contexts_are_rejected() {
    for namespace in ["", "ACCOUNTS", "../accounts", "account records"] {
        assert!(matches!(
            EncryptionContext::new(namespace, RECORD_ID,),
            Err(EncryptionError::InvalidContext)
        ));
    }

    assert!(matches!(
        EncryptionContext::new("accounts", b""),
        Err(EncryptionError::InvalidContext)
    ));
}

#[test]
fn cloned_cipher_can_decrypt_records() {
    let cipher = new_cipher();
    let cloned = cipher.clone();

    let encrypted = cipher.encrypt(&context(), b"secret").unwrap();

    let decrypted = cloned.decrypt(&context(), &encrypted).unwrap();

    assert_eq!(decrypted.as_slice(), b"secret",);
}

#[test]
fn imported_key_can_decrypt_existing_records() {
    // Fixed test key, never used in production.
    let bytes = [42u8; STORAGE_KEY_SIZE];

    let first = StorageCipher::new(StorageKey::from_bytes(&bytes).unwrap());

    let encrypted = first.encrypt(&context(), b"persistent").unwrap();

    drop(first);

    let second = StorageCipher::new(StorageKey::from_bytes(&bytes).unwrap());

    let decrypted = second.decrypt(&context(), &encrypted).unwrap();

    assert_eq!(decrypted.as_slice(), b"persistent",);
}

#[test]
fn key_debug_output_is_redacted() {
    let key = StorageKey::generate().unwrap();

    assert_eq!(format!("{key:?}"), "StorageKey([REDACTED])",);
}

#[test]
fn cipher_debug_output_is_redacted() {
    let cipher = new_cipher();

    assert_eq!(
        format!("{cipher:?}"),
        "StorageCipher { key: StorageKey([REDACTED]) }",
    );
}
