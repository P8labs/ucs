#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
};

use tempfile::TempDir;

use ucs_crypto::{CryptoError, IdentityStore};

const PASSPHRASE: &[u8] = b"ucs-storage-test-passphrase";

fn setup() -> (TempDir, IdentityStore) {
    let temporary = tempfile::tempdir().unwrap();

    let store = IdentityStore::with_root(temporary.path().join("identities")).unwrap();

    (temporary, store)
}

#[test]
fn identity_is_created_and_restored() {
    let (_temporary, store) = setup();

    let first = store.load_or_create("alice.com", PASSPHRASE).unwrap();

    let second = store.load_or_create("alice.com", PASSPHRASE).unwrap();

    assert_eq!(first.public_key(), second.public_key(),);
}

#[test]
fn directory_permissions_are_restricted() {
    let (_temporary, store) = setup();

    let metadata = fs::metadata(store.root()).unwrap();

    assert_eq!(metadata.mode() & 0o7777, 0o700,);
}

#[test]
fn identity_permissions_are_restricted() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    let metadata = fs::metadata(store.root().join("alice.com.key")).unwrap();

    assert_eq!(metadata.mode() & 0o7777, 0o600,);
}

#[test]
fn unsafe_directory_permissions_are_rejected() {
    let (_temporary, store) = setup();

    fs::set_permissions(store.root(), fs::Permissions::from_mode(0o755)).unwrap();

    assert!(matches!(
        store.load("alice.com", PASSPHRASE),
        Err(CryptoError::InvalidFilePermissions)
    ));
}

#[test]
fn unsafe_file_permissions_are_rejected() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

    assert!(matches!(
        store.load("alice.com", PASSPHRASE),
        Err(CryptoError::InvalidFilePermissions)
    ));
}

#[test]
fn symbolic_link_identity_is_rejected() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    symlink(
        store.root().join("alice.com.key"),
        store.root().join("bob.com.key"),
    )
    .unwrap();

    assert!(store.load("bob.com", PASSPHRASE).is_err());
}

#[test]
fn symbolic_link_directory_is_rejected() {
    let (temporary, store) = setup();

    let linked = temporary.path().join("linked");

    symlink(store.root(), &linked).unwrap();

    assert!(IdentityStore::with_root(linked).is_err());
}

#[test]
fn dangling_symbolic_link_is_not_replaced() {
    let (_temporary, store) = setup();

    let path = store.root().join("alice.com.key");

    symlink("missing.key", &path).unwrap();

    assert!(store.load_or_create("alice.com", PASSPHRASE).is_err());

    assert!(fs::symlink_metadata(path).unwrap().file_type().is_symlink());
}

#[test]
fn hard_link_identity_is_rejected() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    fs::hard_link(
        store.root().join("alice.com.key"),
        store.root().join("bob.com.key"),
    )
    .unwrap();

    assert!(matches!(
        store.load("alice.com", PASSPHRASE),
        Err(CryptoError::InvalidLinkCount)
    ));

    assert!(matches!(
        store.load("bob.com", PASSPHRASE),
        Err(CryptoError::InvalidLinkCount)
    ));
}

#[test]
fn directory_cannot_be_used_as_identity() {
    let (_temporary, store) = setup();

    fs::create_dir(store.root().join("alice.com.key")).unwrap();

    assert!(store.load("alice.com", PASSPHRASE).is_err());
}

#[test]
fn truncated_identity_is_rejected() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    fs::write(store.root().join("alice.com.key"), [0u8; 16]).unwrap();

    assert!(matches!(
        store.load("alice.com", PASSPHRASE),
        Err(CryptoError::InvalidEncryptedIdentity)
    ));
}

#[test]
fn oversized_identity_is_rejected() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    fs::write(store.root().join("alice.com.key"), [0u8; 4096]).unwrap();

    assert!(matches!(
        store.load("alice.com", PASSPHRASE),
        Err(CryptoError::InvalidEncryptedIdentity)
    ));
}

#[test]
fn existing_identity_cannot_be_overwritten() {
    let (_temporary, store) = setup();

    let original = store.create("alice.com", PASSPHRASE).unwrap();

    assert!(store.create("alice.com", PASSPHRASE).is_err());

    let restored = store.load("alice.com", PASSPHRASE).unwrap();

    assert_eq!(original.public_key(), restored.public_key(),);
}

#[test]
fn invalid_addresses_are_rejected() {
    let (_temporary, store) = setup();

    for address in [
        "",
        "../alice",
        "/tmp/alice",
        "alice/bob",
        "Alice.com",
        "alice..com",
        "-alice.com",
        "alice-.com",
    ] {
        assert!(matches!(
            store.load_or_create(address, PASSPHRASE),
            Err(CryptoError::InvalidAddress)
        ));
    }
}

#[test]
fn corrupted_identity_is_not_replaced() {
    let (_temporary, store) = setup();

    store.create("alice.com", PASSPHRASE).unwrap();

    let path = store.root().join("alice.com.key");

    let corrupted = [0u8; 8];

    fs::write(&path, corrupted).unwrap();

    assert!(store.load_or_create("alice.com", PASSPHRASE).is_err());

    assert_eq!(fs::read(path).unwrap(), corrupted,);
}

#[test]
fn named_pipe_identity_is_rejected() {
    let (_temporary, store) = setup();

    let path = store.root().join("alice.com.key");

    let status = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .unwrap();

    assert!(status.success());

    assert!(store.load("alice.com", PASSPHRASE).is_err());
}
