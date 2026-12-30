use ucs_crypto::{
    CryptoError, Identity,
    encryption::{
        ENCRYPTED_IDENTITY_SIZE, MAX_PASSPHRASE_SIZE, decrypt_identity, encrypt_identity,
        is_encrypted_identity,
    },
};

const ADDRESS: &str = "alice.com";

const PASSPHRASE: &[u8] = b"test-only-identity-passphrase";

#[test]
fn encryption_preserves_identity() {
    let original = Identity::generate();

    let encrypted = encrypt_identity(&original, ADDRESS, PASSPHRASE).unwrap();

    let restored = decrypt_identity(&encrypted, ADDRESS, PASSPHRASE).unwrap();

    assert_eq!(original.public_key(), restored.public_key(),);
}

#[test]
fn encrypted_identity_has_expected_size() {
    let identity = Identity::generate();

    let encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    assert_eq!(encrypted.len(), ENCRYPTED_IDENTITY_SIZE,);

    assert_eq!(encrypted.len(), 97);

    assert!(is_encrypted_identity(&encrypted));
}

#[test]
fn wrong_passphrase_is_rejected() {
    let identity = Identity::generate();

    let encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, b"wrong-passphrase",),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn different_address_is_rejected() {
    let identity = Identity::generate();

    let encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    assert!(matches!(
        decrypt_identity(&encrypted, "bob.com", PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn repeated_encryption_is_randomized() {
    let identity = Identity::generate();

    let first = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    let second = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    assert_ne!(first, second);

    // Salt and nonce must differ.
    assert_ne!(&first[9..25], &second[9..25]);
    assert_ne!(&first[25..49], &second[25..49]);
}

#[test]
fn modified_ciphertext_is_rejected() {
    let identity = Identity::generate();

    let mut encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    encrypted[49] ^= 1;

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn modified_tag_is_rejected() {
    let identity = Identity::generate();

    let mut encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    encrypted[96] ^= 1;

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn modified_salt_is_rejected() {
    let identity = Identity::generate();

    let mut encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    encrypted[9] ^= 1;

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn modified_nonce_is_rejected() {
    let identity = Identity::generate();

    let mut encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    encrypted[25] ^= 1;

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn unsupported_version_is_rejected() {
    let identity = Identity::generate();

    let mut encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    encrypted[8] = 255;

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, PASSPHRASE,),
        Err(CryptoError::UnsupportedIdentityVersion(255))
    ));
}

#[test]
fn truncated_identity_is_rejected() {
    let identity = Identity::generate();

    let encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE).unwrap();

    assert!(matches!(
        decrypt_identity(&encrypted[..96], ADDRESS, PASSPHRASE,),
        Err(CryptoError::InvalidEncryptedIdentity)
    ));
}

#[test]
fn oversized_identity_is_rejected() {
    let identity = Identity::generate();

    let mut encrypted = encrypt_identity(&identity, ADDRESS, PASSPHRASE)
        .unwrap()
        .to_vec();

    encrypted.push(0);

    assert!(matches!(
        decrypt_identity(&encrypted, ADDRESS, PASSPHRASE,),
        Err(CryptoError::InvalidEncryptedIdentity)
    ));
}

#[test]
fn empty_passphrase_is_rejected() {
    let identity = Identity::generate();

    assert!(matches!(
        encrypt_identity(&identity, ADDRESS, b"",),
        Err(CryptoError::EmptyPassphrase)
    ));
}

#[test]
fn oversized_passphrase_is_rejected() {
    let identity = Identity::generate();

    let passphrase = vec![b'a'; MAX_PASSPHRASE_SIZE + 1];

    assert!(matches!(
        encrypt_identity(&identity, ADDRESS, &passphrase,),
        Err(CryptoError::PassphraseTooLong)
    ));
}

#[test]
fn invalid_address_is_rejected() {
    let identity = Identity::generate();

    assert!(matches!(
        encrypt_identity(&identity, "../alice", PASSPHRASE,),
        Err(CryptoError::InvalidAddress)
    ));
}

#[test]
fn invalid_magic_is_rejected() {
    let mut bytes = [0u8; ENCRYPTED_IDENTITY_SIZE];

    bytes[8] = 1;

    assert!(matches!(
        decrypt_identity(&bytes, ADDRESS, PASSPHRASE,),
        Err(CryptoError::InvalidEncryptedIdentity)
    ));
}
