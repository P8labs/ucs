use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};

use tempfile::TempDir;

use crate::encryption::{
    EncryptionContext, StorageCipher,
    key_protection::{ENCRYPTED_KEY_SIZE, KeyProtectionError},
};

use super::*;

const SECRET: &[u8] = b"test-only-storage-secret";

const WRONG_SECRET: &[u8] = b"incorrect-storage-secret";

fn private_directory() -> TempDir {
    let directory = tempfile::tempdir().unwrap();

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();

    directory
}

#[test]
fn creates_encrypted_key_file() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    let path = directory.path().join("storage.key");

    let metadata = fs::metadata(&path).unwrap();

    assert_eq!(metadata.len(), ENCRYPTED_KEY_SIZE as u64,);

    assert_eq!(metadata.permissions().mode() & 0o7777, 0o600,);

    let record = fs::read(path).unwrap();

    assert_eq!(&record[..8], b"UCSSTKEY");
}

#[test]
fn key_survives_store_reopening() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    let key = store.create(SECRET).unwrap();

    let cipher = StorageCipher::new(key);

    let context = EncryptionContext::new("accounts", b"persistent-account").unwrap();

    let encrypted = cipher.encrypt(&context, b"Persistent metadata").unwrap();

    drop(cipher);
    drop(store);

    let reopened = StorageKeyStore::open(directory.path()).unwrap();

    let restored_key = reopened.load(SECRET).unwrap();

    let restored_cipher = StorageCipher::new(restored_key);

    let plaintext = restored_cipher.decrypt(&context, &encrypted).unwrap();

    assert_eq!(plaintext.as_slice(), b"Persistent metadata",);
}

#[test]
fn existing_key_cannot_be_overwritten() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    let path = directory.path().join("storage.key");

    let original = fs::read(&path).unwrap();

    assert!(matches!(
        store.create(WRONG_SECRET),
        Err(KeyStoreError::AlreadyExists)
    ));

    assert_eq!(fs::read(&path).unwrap(), original,);

    assert!(store.load(SECRET).is_ok());
}

#[test]
fn missing_key_is_not_regenerated() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    assert!(matches!(store.load(SECRET), Err(KeyStoreError::NotFound)));

    assert!(!directory.path().join("storage.key").exists());
}

#[test]
fn wrong_secret_does_not_modify_key() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    let path = directory.path().join("storage.key");

    let original = fs::read(&path).unwrap();

    assert!(matches!(
        store.load(WRONG_SECRET),
        Err(KeyStoreError::Protection(
            KeyProtectionError::AuthenticationFailed
        ))
    ));

    assert_eq!(fs::read(&path).unwrap(), original,);
}

#[test]
fn rejects_insecure_directory_permissions() {
    let directory = private_directory();

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o755)).unwrap();

    assert!(matches!(
        StorageKeyStore::open(directory.path()),
        Err(KeyStoreError::InvalidDirectory)
    ));
}

#[test]
fn rejects_insecure_key_permissions() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    fs::set_permissions(
        directory.path().join("storage.key"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();

    assert!(matches!(
        store.load(SECRET),
        Err(KeyStoreError::InvalidFile)
    ));
}

#[test]
fn rejects_relative_directory_paths() {
    assert!(matches!(
        StorageKeyStore::open("."),
        Err(KeyStoreError::InvalidDirectory)
    ));
}

#[test]
fn rejects_symbolic_link_directory() {
    let directory = private_directory();
    let parent = private_directory();

    let link = parent.path().join("linked");

    symlink(directory.path(), &link).unwrap();

    assert!(StorageKeyStore::open(&link).is_err());
}

#[test]
fn rejects_symbolic_link_key() {
    let directory = private_directory();
    let target = private_directory();

    let target_store = StorageKeyStore::open(target.path()).unwrap();

    target_store.create(SECRET).unwrap();

    symlink(
        target.path().join("storage.key"),
        directory.path().join("storage.key"),
    )
    .unwrap();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    assert!(store.load(SECRET).is_err());
}

#[test]
fn rejects_hard_linked_key() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    fs::hard_link(
        directory.path().join("storage.key"),
        directory.path().join("duplicate.key"),
    )
    .unwrap();

    assert!(matches!(
        store.load(SECRET),
        Err(KeyStoreError::InvalidFile)
    ));
}

#[test]
fn rejects_directory_as_key_file() {
    let directory = private_directory();

    fs::create_dir(directory.path().join("storage.key")).unwrap();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    assert!(store.load(SECRET).is_err());
}

#[test]
fn rejects_fifo_as_key_file() {
    use rustix::fs::{CWD, FileType, Mode, mknodat};

    let directory = private_directory();

    let path = directory.path().join("storage.key");

    mknodat(CWD, &path, FileType::Fifo, Mode::RUSR | Mode::WUSR, 0).unwrap();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    assert!(matches!(
        store.load(SECRET),
        Err(KeyStoreError::InvalidFile)
    ));
}

#[test]
fn rejects_truncated_key_file() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    let path = directory.path().join("storage.key");

    let mut record = fs::read(&path).unwrap();

    record.pop();

    fs::write(&path, record).unwrap();

    assert!(matches!(
        store.load(SECRET),
        Err(KeyStoreError::InvalidFile)
    ));
}

#[test]
fn rejects_oversized_key_file() {
    let directory = private_directory();

    let store = StorageKeyStore::open(directory.path()).unwrap();

    store.create(SECRET).unwrap();

    let path = directory.path().join("storage.key");

    let mut record = fs::read(&path).unwrap();

    record.push(0);

    fs::write(&path, record).unwrap();

    assert!(matches!(
        store.load(SECRET),
        Err(KeyStoreError::InvalidFile)
    ));
}

#[test]
fn concurrent_creation_has_one_winner() {
    use std::{
        sync::{Arc, Barrier},
        thread,
    };

    let directory = private_directory();

    let barrier = Arc::new(Barrier::new(2));

    let mut workers = Vec::new();

    for _ in 0..2 {
        let path = directory.path().to_path_buf();

        let barrier = Arc::clone(&barrier);

        workers.push(thread::spawn(move || {
            let store = StorageKeyStore::open(path).unwrap();

            barrier.wait();

            store.create(SECRET)
        }));
    }

    let mut successful = 0;
    let mut rejected = 0;

    for worker in workers {
        match worker.join().unwrap() {
            Ok(_) => successful += 1,

            Err(KeyStoreError::AlreadyExists) => {
                rejected += 1;
            }

            Err(error) => {
                panic!("Unexpected error: {error}");
            }
        }
    }

    assert_eq!(successful, 1);
    assert_eq!(rejected, 1);

    let store = StorageKeyStore::open(directory.path()).unwrap();

    assert!(store.load(SECRET).is_ok());

    let entries: Vec<_> = fs::read_dir(directory.path())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(entries.len(), 1);

    assert_eq!(entries[0].file_name(), "storage.key",);
}
