use std::sync::Arc;

use tokio::sync::Barrier;

use ucs_crypto::Identity;

use ucs_storage::{Database, IdentityRegistry, RegistrationOutcome, StorageError};

#[tokio::test]
async fn independent_pools_cannot_replace_identity() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("ucs.db");

    let database_a = Database::open(&path).await.unwrap();

    let database_b = Database::open(&path).await.unwrap();

    let registry_a = IdentityRegistry::new(database_a.clone());

    let registry_b = IdentityRegistry::new(database_b.clone());

    let key_a = Identity::generate().public_key();
    let key_b = Identity::generate().public_key();

    let barrier = Arc::new(Barrier::new(2));

    let task_a = {
        let registry = registry_a.clone();
        let barrier = barrier.clone();

        tokio::spawn(async move {
            barrier.wait().await;

            registry
                .register_or_verify("alice.com", &key_a)
                .await
                .unwrap()
        })
    };

    let task_b = {
        let registry = registry_b.clone();
        let barrier = barrier.clone();

        tokio::spawn(async move {
            barrier.wait().await;

            registry
                .register_or_verify("alice.com", &key_b)
                .await
                .unwrap()
        })
    };

    let result_a = task_a.await.unwrap();
    let result_b = task_b.await.unwrap();

    let winner = match (result_a, result_b) {
        (RegistrationOutcome::Registered, RegistrationOutcome::KeyMismatch) => key_a,

        (RegistrationOutcome::KeyMismatch, RegistrationOutcome::Registered) => key_b,

        outcomes => {
            panic!("Unexpected outcomes: {outcomes:?}");
        }
    };

    for registry in [&registry_a, &registry_b] {
        let record = registry.lookup("alice.com").await.unwrap().unwrap();

        assert_eq!(record.public_key, winner);
        assert_eq!(registry.count().await.unwrap(), 1);
    }

    database_a.close().await;
    database_b.close().await;
}

#[tokio::test]
async fn concurrent_database_initialization_is_safe() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("ucs.db");

    let (first, second) = tokio::join!(Database::open(&path), Database::open(&path),);

    let mut successful = 0;

    for result in [first, second] {
        match result {
            Ok(database) => {
                assert_eq!(
                    database.schema_version().await.unwrap(),
                    ucs_storage::SCHEMA_VERSION,
                );

                successful += 1;

                database.close().await;
            }

            Err(StorageError::Database(error)) => {
                let busy = error
                    .as_database_error()
                    .and_then(|error| error.code())
                    .and_then(|code| code.parse::<i32>().ok())
                    .is_some_and(|code| matches!(code & 0xff, 5 | 6));

                assert!(busy, "Unexpected database error: {error}");
            }

            Err(error) => {
                panic!("Unexpected storage error: {error}");
            }
        }
    }

    assert!(successful >= 1);

    let database = Database::open(&path).await.unwrap();

    let registry = IdentityRegistry::new(database.clone());

    let key = Identity::generate().public_key();

    assert_eq!(
        registry
            .register_or_verify("alice.com", &key)
            .await
            .unwrap(),
        RegistrationOutcome::Registered,
    );

    database.close().await;
}

#[tokio::test]
async fn failed_registration_leaves_no_identity() {
    let temporary = tempfile::tempdir().unwrap();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let registry = IdentityRegistry::new(database.clone());

    sqlx::query(
        r#"
        CREATE TRIGGER test_reject_registration
        AFTER INSERT ON identities
        BEGIN
            SELECT RAISE(
                ABORT,
                'injected registration failure'
            );
        END
        "#,
    )
    .execute(database.pool())
    .await
    .unwrap();

    let key = Identity::generate().public_key();

    assert!(matches!(
        registry.register_or_verify("alice.com", &key).await,
        Err(StorageError::Database(_))
    ));

    assert_eq!(registry.count().await.unwrap(), 0);

    assert!(registry.lookup("alice.com").await.unwrap().is_none());

    sqlx::query("DROP TRIGGER test_reject_registration")
        .execute(database.pool())
        .await
        .unwrap();

    assert_eq!(
        registry
            .register_or_verify("alice.com", &key)
            .await
            .unwrap(),
        RegistrationOutcome::Registered,
    );

    database.close().await;
}

#[tokio::test]
async fn weak_stored_key_is_never_accepted() {
    let temporary = tempfile::tempdir().unwrap();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let registry = IdentityRegistry::new(database.clone());

    let mut weak_key = [0u8; 32];
    weak_key[0] = 1;

    sqlx::query(
        r#"
        INSERT INTO identities (
            address,
            public_key,
            created_at
        )
        VALUES (?, ?, ?)
        "#,
    )
    .bind("alice.com")
    .bind(weak_key.as_slice())
    .bind(0i64)
    .execute(database.pool())
    .await
    .unwrap();

    assert!(matches!(
        registry.lookup("alice.com").await,
        Err(StorageError::InvalidIdentityRecord)
    ));

    let valid_key = Identity::generate().public_key();

    assert!(matches!(
        registry.register_or_verify("alice.com", &valid_key).await,
        Err(StorageError::InvalidIdentityRecord)
    ));

    assert_eq!(registry.count().await.unwrap(), 1);

    database.close().await;
}

#[tokio::test]
async fn malformed_stored_key_is_rejected() {
    let temporary = tempfile::tempdir().unwrap();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let registry = IdentityRegistry::new(database.clone());

    let mut connection = database.pool().acquire().await.unwrap();

    sqlx::query("PRAGMA ignore_check_constraints = ON")
        .execute(&mut *connection)
        .await
        .unwrap();

    sqlx::query(
        r#"
        INSERT INTO identities (
            address,
            public_key,
            created_at
        )
        VALUES (?, ?, ?)
        "#,
    )
    .bind("alice.com")
    .bind(vec![1u8; 31])
    .bind(0i64)
    .execute(&mut *connection)
    .await
    .unwrap();

    sqlx::query("PRAGMA ignore_check_constraints = OFF")
        .execute(&mut *connection)
        .await
        .unwrap();

    drop(connection);

    assert!(matches!(
        registry.lookup("alice.com").await,
        Err(StorageError::InvalidIdentityRecord)
    ));

    let key = Identity::generate().public_key();

    assert!(matches!(
        registry.register_or_verify("alice.com", &key).await,
        Err(StorageError::InvalidIdentityRecord)
    ));

    database.close().await;
}

#[tokio::test]
async fn closed_pool_does_not_bypass_identity_binding() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("ucs.db");

    let database_a = Database::open(&path).await.unwrap();

    let database_b = Database::open(&path).await.unwrap();

    let registry_a = IdentityRegistry::new(database_a.clone());

    let registry_b = IdentityRegistry::new(database_b.clone());

    let original = Identity::generate().public_key();
    let conflicting = Identity::generate().public_key();

    registry_a
        .register_or_verify("alice.com", &original)
        .await
        .unwrap();

    database_a.close().await;

    assert!(matches!(
        registry_a.register_or_verify("alice.com", &original).await,
        Err(StorageError::Database(_))
    ));

    assert_eq!(
        registry_b
            .register_or_verify("alice.com", &original)
            .await
            .unwrap(),
        RegistrationOutcome::Verified,
    );

    assert_eq!(
        registry_b
            .register_or_verify("alice.com", &conflicting)
            .await
            .unwrap(),
        RegistrationOutcome::KeyMismatch,
    );

    database_b.close().await;
}

#[tokio::test]
async fn healthy_database_passes_integrity_check() {
    let temporary = tempfile::tempdir().unwrap();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    database.integrity_check().await.unwrap();

    database.close().await;
}
