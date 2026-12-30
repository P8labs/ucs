#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    sync::{Arc, Barrier},
    thread,
};

use tempfile::TempDir;

use ucs_crypto::{CryptoError, IdentityFormat, IdentityStore, encryption::ENCRYPTED_IDENTITY_SIZE};

const ADDRESS: &str = "alice.com";

const PASSPHRASE: &[u8] = b"test-only-passphrase";

fn setup() -> (TempDir, IdentityStore) {
    let temporary = tempfile::tempdir().unwrap();

    let store = IdentityStore::with_root(temporary.path().join("identities")).unwrap();

    (temporary, store)
}

#[test]
fn encrypted_identity_can_be_created_and_loaded() {
    let (_temporary, store) = setup();

    let original = store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    let restored = store.load_encrypted(ADDRESS, PASSPHRASE).unwrap();

    assert_eq!(original.public_key(), restored.public_key(),);
}

#[test]
fn encrypted_identity_has_correct_size() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    let metadata = fs::metadata(store.root().join("alice.com.key")).unwrap();

    assert_eq!(metadata.len(), ENCRYPTED_IDENTITY_SIZE as u64,);
}

#[test]
fn encrypted_identity_has_secure_permissions() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    let metadata = fs::metadata(store.root().join("alice.com.key")).unwrap();

    assert_eq!(metadata.mode() & 0o7777, 0o600,);

    assert_eq!(metadata.nlink(), 1);
}

#[test]
fn legacy_format_is_detected() {
    let (_temporary, store) = setup();

    store.create(ADDRESS).unwrap();

    assert_eq!(store.format(ADDRESS).unwrap(), IdentityFormat::Legacy,);
}

#[test]
fn encrypted_format_is_detected() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    assert_eq!(store.format(ADDRESS).unwrap(), IdentityFormat::EncryptedV1,);
}

#[test]
fn encrypted_identity_requires_passphrase() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    assert!(matches!(
        store.load(ADDRESS),
        Err(CryptoError::PassphraseRequired)
    ));
}

#[test]
fn encrypted_api_rejects_legacy_identity() {
    let (_temporary, store) = setup();

    store.create(ADDRESS).unwrap();

    assert!(matches!(
        store.load_encrypted(ADDRESS, PASSPHRASE,),
        Err(CryptoError::LegacyIdentity)
    ));
}

#[test]
fn wrong_passphrase_does_not_replace_identity() {
    let (_temporary, store) = setup();

    let original = store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    let before = fs::read(&path).unwrap();

    assert!(matches!(
        store.load_or_create_encrypted(ADDRESS, b"wrong-passphrase",),
        Err(CryptoError::DecryptionFailed)
    ));

    assert_eq!(fs::read(&path).unwrap(), before,);

    assert_eq!(
        store
            .load_encrypted(ADDRESS, PASSPHRASE)
            .unwrap()
            .public_key(),
        original.public_key(),
    );
}

#[test]
fn encrypted_identity_cannot_be_overwritten() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    assert!(matches!(
        store.create_encrypted(ADDRESS, b"another-passphrase",),
        Err(CryptoError::IdentityAlreadyExists)
    ));
}

#[test]
fn legacy_creation_cannot_overwrite_encrypted_key() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    assert!(matches!(
        store.create(ADDRESS),
        Err(CryptoError::IdentityAlreadyExists)
    ));
}

#[test]
fn encrypted_creation_cannot_overwrite_legacy_key() {
    let (_temporary, store) = setup();

    let original = store.create(ADDRESS).unwrap();

    assert!(matches!(
        store.create_encrypted(ADDRESS, PASSPHRASE,),
        Err(CryptoError::IdentityAlreadyExists)
    ));

    assert_eq!(
        store.load(ADDRESS).unwrap().public_key(),
        original.public_key(),
    );
}

#[test]
fn encrypted_identity_rejects_unsafe_permissions() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();

    assert!(matches!(
        store.load_encrypted(ADDRESS, PASSPHRASE,),
        Err(CryptoError::InvalidFilePermissions)
    ));
}

#[test]
fn corrupted_encrypted_identity_is_not_replaced() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    let mut bytes = fs::read(&path).unwrap();

    bytes[49] ^= 1;

    fs::write(&path, &bytes).unwrap();

    assert!(matches!(
        store.load_or_create_encrypted(ADDRESS, PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));

    assert_eq!(fs::read(path).unwrap(), bytes,);
}

#[test]
fn encrypted_identity_is_not_bound_to_wrong_address() {
    let (_temporary, store) = setup();

    store.create_encrypted(ADDRESS, PASSPHRASE).unwrap();

    fs::rename(
        store.root().join("alice.com.key"),
        store.root().join("bob.com.key"),
    )
    .unwrap();

    assert!(matches!(
        store.load_encrypted("bob.com", PASSPHRASE,),
        Err(CryptoError::DecryptionFailed)
    ));
}

#[test]
fn concurrent_encrypted_initialization_is_consistent() {
    const WORKERS: usize = 4;

    let (_temporary, store) = setup();

    let store = Arc::new(store);

    let barrier = Arc::new(Barrier::new(WORKERS));

    let mut workers = Vec::new();

    for _ in 0..WORKERS {
        let store = Arc::clone(&store);
        let barrier = Arc::clone(&barrier);

        workers.push(thread::spawn(move || {
            barrier.wait();

            store
                .load_or_create_encrypted(ADDRESS, PASSPHRASE)
                .unwrap()
                .public_key()
        }));
    }

    let keys: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();

    for key in &keys {
        assert_eq!(*key, keys[0]);
    }

    assert_eq!(fs::read_dir(store.root()).unwrap().count(), 1,);
}

#[test]
fn empty_passphrase_does_not_create_file() {
    let (_temporary, store) = setup();

    assert!(matches!(
        store.create_encrypted(ADDRESS, b""),
        Err(CryptoError::EmptyPassphrase)
    ));

    assert!(!store.root().join("alice.com.key").exists());
}

#[test]
fn concurrent_different_passphrases_have_one_winner() {
    let (_temporary, store) = setup();

    let store = Arc::new(store);
    let barrier = Arc::new(Barrier::new(2));

    let mut workers = Vec::new();

    for passphrase in [b"passphrase-one".as_slice(), b"passphrase-two".as_slice()] {
        let store = Arc::clone(&store);
        let barrier = Arc::clone(&barrier);

        workers.push(thread::spawn(move || {
            barrier.wait();

            store.load_or_create_encrypted(ADDRESS, passphrase)
        }));
    }

    let mut successes = 0;
    let mut rejected = 0;

    for worker in workers {
        match worker.join().unwrap() {
            Ok(_) => successes += 1,

            Err(CryptoError::DecryptionFailed) => {
                rejected += 1;
            }

            Err(error) => {
                panic!("Unexpected error: {error}");
            }
        }
    }

    assert_eq!(successes, 1);
    assert_eq!(rejected, 1);

    assert_eq!(fs::read_dir(store.root()).unwrap().count(), 1,);
}
