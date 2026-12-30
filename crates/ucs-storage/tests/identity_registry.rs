use tempfile::TempDir;

use ucs_crypto::Identity;

use ucs_storage::{Database, IdentityRegistry, RegistrationOutcome, StorageError};

async fn setup() -> (TempDir, Database, IdentityRegistry) {
    let temporary = tempfile::tempdir().unwrap();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let registry = IdentityRegistry::new(database.clone());

    (temporary, database, registry)
}

#[tokio::test]
async fn first_identity_is_registered() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    let result = registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    assert_eq!(result, RegistrationOutcome::Registered,);

    assert_eq!(registry.count().await.unwrap(), 1,);

    database.close().await;
}

#[tokio::test]
async fn matching_identity_is_verified() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    let result = registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    assert_eq!(result, RegistrationOutcome::Verified,);

    assert_eq!(registry.count().await.unwrap(), 1,);

    database.close().await;
}

#[tokio::test]
async fn different_public_key_is_rejected() {
    let (_temporary, database, registry) = setup().await;

    let original = Identity::generate().public_key();
    let conflicting = Identity::generate().public_key();

    registry
        .register_or_verify("alice.com", &original)
        .await
        .unwrap();

    let result = registry
        .register_or_verify("alice.com", &conflicting)
        .await
        .unwrap();

    assert_eq!(result, RegistrationOutcome::KeyMismatch,);

    let record = registry.lookup("alice.com").await.unwrap().unwrap();

    assert_eq!(record.public_key, original);

    database.close().await;
}

#[tokio::test]
async fn different_addresses_are_independent() {
    let (_temporary, database, registry) = setup().await;

    let alice = Identity::generate().public_key();
    let bob = Identity::generate().public_key();

    for (address, key) in [("alice.com", alice), ("bob.com", bob)] {
        assert_eq!(
            registry.register_or_verify(address, &key).await.unwrap(),
            RegistrationOutcome::Registered,
        );
    }

    assert_eq!(registry.count().await.unwrap(), 2,);

    database.close().await;
}

#[tokio::test]
async fn missing_identity_returns_none() {
    let (_temporary, database, registry) = setup().await;

    assert!(registry.lookup("missing.com").await.unwrap().is_none());

    database.close().await;
}

#[tokio::test]
async fn lookup_returns_registered_identity() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    let record = registry.lookup("alice.com").await.unwrap().unwrap();

    assert_eq!(record.address, "alice.com");
    assert_eq!(record.public_key, key);
    assert!(record.created_at > 0);

    database.close().await;
}

#[tokio::test]
async fn verification_preserves_creation_timestamp() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    let before = registry.lookup("alice.com").await.unwrap().unwrap();

    registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    let after = registry.lookup("alice.com").await.unwrap().unwrap();

    assert_eq!(before, after);

    database.close().await;
}

#[tokio::test]
async fn invalid_addresses_are_rejected() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    for address in [
        "",
        "Alice.com",
        "../alice.com",
        "alice..com",
        ".alice.com",
        "alice.com.",
        "-alice.com",
        "alice-.com",
        "alice com",
        "alice/com",
        "alice_com",
        "alice.com\0",
    ] {
        assert!(
            matches!(
                registry.register_or_verify(address, &key).await,
                Err(StorageError::InvalidAddress)
            ),
            "Unexpectedly accepted: {address:?}"
        );
    }

    assert_eq!(registry.count().await.unwrap(), 0,);

    database.close().await;
}

#[tokio::test]
async fn oversized_address_labels_are_rejected() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    let address = format!("{}.com", "a".repeat(64),);

    assert!(matches!(
        registry.register_or_verify(&address, &key).await,
        Err(StorageError::InvalidAddress)
    ));

    database.close().await;
}

#[tokio::test]
async fn weak_public_key_is_rejected() {
    let (_temporary, database, registry) = setup().await;

    // Compressed Edwards identity point.
    let mut weak_key = [0u8; 32];
    weak_key[0] = 1;

    assert!(matches!(
        registry.register_or_verify("alice.com", &weak_key,).await,
        Err(StorageError::InvalidPublicKey)
    ));

    assert_eq!(registry.count().await.unwrap(), 0,);

    database.close().await;
}

#[tokio::test]
async fn invalid_lookup_address_is_rejected() {
    let (_temporary, database, registry) = setup().await;

    assert!(matches!(
        registry.lookup("../alice.com").await,
        Err(StorageError::InvalidAddress)
    ));

    database.close().await;
}

#[tokio::test]
async fn identity_binding_survives_database_restart() {
    let temporary = tempfile::tempdir().unwrap();

    let path = temporary.path().join("ucs.db");

    let original = Identity::generate().public_key();
    let conflicting = Identity::generate().public_key();

    {
        let database = Database::open(&path).await.unwrap();

        let registry = IdentityRegistry::new(database.clone());

        assert_eq!(
            registry
                .register_or_verify("alice.com", &original,)
                .await
                .unwrap(),
            RegistrationOutcome::Registered,
        );

        database.close().await;
    }

    {
        let database = Database::open(&path).await.unwrap();

        let registry = IdentityRegistry::new(database.clone());

        assert_eq!(
            registry
                .register_or_verify("alice.com", &original,)
                .await
                .unwrap(),
            RegistrationOutcome::Verified,
        );

        assert_eq!(
            registry
                .register_or_verify("alice.com", &conflicting,)
                .await
                .unwrap(),
            RegistrationOutcome::KeyMismatch,
        );

        assert_eq!(registry.count().await.unwrap(), 1,);

        database.close().await;
    }
}

#[tokio::test]
async fn closed_database_cannot_verify_identity() {
    let (_temporary, database, registry) = setup().await;

    let key = Identity::generate().public_key();

    registry
        .register_or_verify("alice.com", &key)
        .await
        .unwrap();

    database.close().await;

    assert!(matches!(
        registry.register_or_verify("alice.com", &key).await,
        Err(StorageError::Database(_))
    ));
}
