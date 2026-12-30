#![cfg(target_os = "linux")]

use std::fs;

use ucs_crypto::{
    CryptoError, IdentityStore,
    auth::{generate_challenge, sign_challenge, verify_challenge},
    encryption::ENCRYPTED_IDENTITY_SIZE,
};

const ADDRESS: &str = "alice.com";

const PASSPHRASE: &[u8] = b"ucs-test-identity-passphrase";

const CHANNEL_BINDING: [u8; 32] = [42; 32];

#[test]
fn restored_identity_can_authenticate() {
    let temporary = tempfile::tempdir().unwrap();

    let root = temporary.path().join("identities");

    let store = IdentityStore::with_root(&root).unwrap();

    let original = store.create(ADDRESS, PASSPHRASE).unwrap();

    let public_key = original.public_key();

    drop(original);
    drop(store);

    // Simulate reopening the identity store.
    let store = IdentityStore::with_root(&root).unwrap();

    let restored = store.load(ADDRESS, PASSPHRASE).unwrap();

    assert_eq!(restored.public_key(), public_key,);

    let challenge = generate_challenge();

    let signature = sign_challenge(&restored, ADDRESS, &challenge, &CHANNEL_BINDING);

    assert!(
        verify_challenge(
            ADDRESS,
            &public_key,
            &challenge,
            &CHANNEL_BINDING,
            &signature,
        )
        .is_ok()
    );
}

#[test]
fn restored_identity_rejects_wrong_channel_binding() {
    let temporary = tempfile::tempdir().unwrap();

    let store = IdentityStore::with_root(temporary.path().join("identities")).unwrap();

    store.create(ADDRESS, PASSPHRASE).unwrap();

    let identity = store.load(ADDRESS, PASSPHRASE).unwrap();

    let challenge = generate_challenge();

    let signature = sign_challenge(&identity, ADDRESS, &challenge, &CHANNEL_BINDING);

    let wrong_binding = [43u8; 32];

    assert!(
        verify_challenge(
            ADDRESS,
            &identity.public_key(),
            &challenge,
            &wrong_binding,
            &signature,
        )
        .is_err()
    );
}

#[test]
fn persistent_identity_contains_no_raw_seed() {
    let temporary = tempfile::tempdir().unwrap();

    let store = IdentityStore::with_root(temporary.path().join("identities")).unwrap();

    let identity = store.create(ADDRESS, PASSPHRASE).unwrap();

    let seed = zeroize::Zeroizing::new(identity.private_key_bytes());

    let bytes = fs::read(store.root().join("alice.com.key")).unwrap();

    assert_eq!(bytes.len(), ENCRYPTED_IDENTITY_SIZE,);

    assert!(!bytes.windows(seed.len()).any(|window| window == &seed[..]));
}

#[test]
fn failed_unlock_does_not_change_identity() {
    let temporary = tempfile::tempdir().unwrap();

    let store = IdentityStore::with_root(temporary.path().join("identities")).unwrap();

    let original = store.create(ADDRESS, PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    let before = fs::read(&path).unwrap();

    for passphrase in [
        b"wrong-passphrase".as_slice(),
        b"another-wrong-passphrase".as_slice(),
    ] {
        assert!(matches!(
            store.load_or_create(ADDRESS, passphrase,),
            Err(CryptoError::DecryptionFailed)
        ));
    }

    assert_eq!(fs::read(&path).unwrap(), before,);

    let restored = store.load(ADDRESS, PASSPHRASE).unwrap();

    assert_eq!(restored.public_key(), original.public_key(),);
}

#[test]
fn identity_remains_stable_across_store_restarts() {
    let temporary = tempfile::tempdir().unwrap();

    let root = temporary.path().join("identities");

    let original_key = {
        let store = IdentityStore::with_root(&root).unwrap();

        store
            .load_or_create(ADDRESS, PASSPHRASE)
            .unwrap()
            .public_key()
    };

    for _ in 0..5 {
        let store = IdentityStore::with_root(&root).unwrap();

        let identity = store.load_or_create(ADDRESS, PASSPHRASE).unwrap();

        assert_eq!(identity.public_key(), original_key,);
    }

    assert_eq!(fs::read_dir(&root).unwrap().count(), 1,);
}
