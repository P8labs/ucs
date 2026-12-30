#![cfg(target_os = "linux")]

use std::{
    fs,
    sync::{Arc, Barrier},
    thread,
};

use tempfile::TempDir;

use ucs_crypto::{CryptoError, IdentityStore, encryption::ENCRYPTED_IDENTITY_SIZE};

const PASSPHRASE: &[u8] = b"ucs-storage-test-passphrase";
fn setup() -> (TempDir, IdentityStore) {
    let temporary = tempfile::tempdir().unwrap();

    let store = IdentityStore::with_root(temporary.path().join("identities")).unwrap();

    (temporary, store)
}

fn temporary_files(store: &IdentityStore) -> usize {
    fs::read_dir(store.root())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count()
}

#[test]
fn identity_is_published_completely() {
    let (_temporary, store) = setup();

    let identity = store.create("alice.com", PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    assert_eq!(
        fs::metadata(path).unwrap().len(),
        ENCRYPTED_IDENTITY_SIZE as u64,
    );

    assert_eq!(
        store.load("alice.com", PASSPHRASE).unwrap().public_key(),
        identity.public_key(),
    );

    assert_eq!(temporary_files(&store), 0);
}

#[test]
fn existing_identity_is_never_replaced() {
    let (_temporary, store) = setup();

    let first = store.create("alice.com", PASSPHRASE).unwrap();

    assert!(matches!(
        store.create("alice.com", PASSPHRASE),
        Err(CryptoError::IdentityAlreadyExists)
    ));

    let restored = store.load("alice.com", PASSPHRASE).unwrap();

    assert_eq!(first.public_key(), restored.public_key(),);

    assert_eq!(temporary_files(&store), 0);
}

#[test]
fn concurrent_load_or_create_returns_same_identity() {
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
                .load_or_create("alice.com", PASSPHRASE)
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

    assert_eq!(
        store.load("alice.com", PASSPHRASE).unwrap().public_key(),
        keys[0],
    );

    assert_eq!(temporary_files(&store), 0);
}

#[test]
fn concurrent_create_has_exactly_one_winner() {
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

            store.create("alice.com", PASSPHRASE)
        }));
    }

    let mut winners = Vec::new();
    let mut conflicts = 0;

    for worker in workers {
        match worker.join().unwrap() {
            Ok(identity) => {
                winners.push(identity.public_key());
            }

            Err(CryptoError::IdentityAlreadyExists) => {
                conflicts += 1;
            }

            Err(error) => {
                panic!("Unexpected error: {error}");
            }
        }
    }

    assert_eq!(winners.len(), 1);
    assert_eq!(conflicts, WORKERS - 1);

    assert_eq!(
        store.load("alice.com", PASSPHRASE).unwrap().public_key(),
        winners[0],
    );

    assert_eq!(temporary_files(&store), 0);
}

#[test]
fn different_addresses_have_independent_identities() {
    let (_temporary, store) = setup();

    let alice = store.load_or_create("alice.com", PASSPHRASE).unwrap();

    let bob = store.load_or_create("bob.com", PASSPHRASE).unwrap();

    assert_ne!(alice.public_key(), bob.public_key(),);

    assert_eq!(temporary_files(&store), 0);
}

#[test]
fn corrupted_identity_is_not_overwritten() {
    let (_temporary, store) = setup();

    let path = store.root().join("alice.com.key");

    store.create("alice.com", PASSPHRASE).unwrap();

    fs::write(&path, [0u8; 8]).unwrap();

    assert!(store.load_or_create("alice.com", PASSPHRASE).is_err());

    assert_eq!(fs::read(path).unwrap(), [0u8; 8],);

    assert_eq!(temporary_files(&store), 0);
}
