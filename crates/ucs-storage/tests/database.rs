use tempfile::TempDir;

use ucs_storage::{Database, SCHEMA_VERSION, StorageError};

fn setup() -> TempDir {
    tempfile::tempdir().unwrap()
}

#[tokio::test]
async fn database_is_created() {
    let temporary = setup();

    let path = temporary.path().join("ucs.db");

    let database = Database::open(&path).await.unwrap();

    assert!(path.is_file());

    database.close().await;
}

#[tokio::test]
async fn parent_directories_are_created() {
    let temporary = setup();

    let path = temporary
        .path()
        .join("relay")
        .join("storage")
        .join("ucs.db");

    let database = Database::open(&path).await.unwrap();

    assert!(path.is_file());

    database.close().await;
}

#[tokio::test]
async fn schema_is_initialized() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    assert_eq!(database.schema_version().await.unwrap(), SCHEMA_VERSION,);

    let count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM sqlite_schema
        WHERE type = 'table'
          AND name = 'identities'
        "#,
    )
    .fetch_one(database.pool())
    .await
    .unwrap();

    assert_eq!(count, 1);

    database.close().await;
}

#[tokio::test]
async fn database_can_be_reopened() {
    let temporary = setup();

    let path = temporary.path().join("ucs.db");

    let database = Database::open(&path).await.unwrap();

    database.close().await;

    let database = Database::open(&path).await.unwrap();

    assert_eq!(database.schema_version().await.unwrap(), SCHEMA_VERSION,);

    database.close().await;
}

#[tokio::test]
async fn wal_mode_is_enabled() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(database.pool())
        .await
        .unwrap();

    assert_eq!(mode.to_lowercase(), "wal");

    database.close().await;
}

#[tokio::test]
async fn full_synchronous_mode_is_enabled() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let mode: i64 = sqlx::query_scalar("PRAGMA synchronous")
        .fetch_one(database.pool())
        .await
        .unwrap();

    assert_eq!(mode, 2);

    database.close().await;
}

#[tokio::test]
async fn foreign_keys_are_enabled() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(database.pool())
        .await
        .unwrap();

    assert_eq!(enabled, 1);

    database.close().await;
}

#[tokio::test]
async fn recursive_triggers_are_enabled() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let enabled: i64 = sqlx::query_scalar("PRAGMA recursive_triggers")
        .fetch_one(database.pool())
        .await
        .unwrap();

    assert_eq!(enabled, 1);

    database.close().await;
}

#[tokio::test]
async fn unsupported_schema_version_is_rejected() {
    let temporary = setup();

    let path = temporary.path().join("ucs.db");

    let database = Database::open(&path).await.unwrap();

    sqlx::query("PRAGMA user_version = 999")
        .execute(database.pool())
        .await
        .unwrap();

    database.close().await;

    assert!(matches!(
        Database::open(&path).await,
        Err(StorageError::UnsupportedSchemaVersion(999))
    ));
}

#[tokio::test]
async fn missing_security_trigger_is_rejected() {
    let temporary = setup();

    let path = temporary.path().join("ucs.db");

    let database = Database::open(&path).await.unwrap();

    sqlx::query("DROP TRIGGER identities_prevent_update")
        .execute(database.pool())
        .await
        .unwrap();

    database.close().await;

    assert!(matches!(
        Database::open(&path).await,
        Err(StorageError::InvalidSchema)
    ));
}

#[tokio::test]
async fn database_health_check_succeeds() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    database.health_check().await.unwrap();

    database.close().await;
}

#[tokio::test]
async fn database_clones_share_connection_pool() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let clone = database.clone();

    clone.health_check().await.unwrap();

    database.close().await;

    assert!(clone.health_check().await.is_err());
}

#[tokio::test]
async fn invalid_public_key_length_is_rejected() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let result = sqlx::query(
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
    .bind(vec![0u8; 31])
    .bind(0i64)
    .execute(database.pool())
    .await;

    assert!(result.is_err());

    database.close().await;
}

#[tokio::test]
async fn identity_binding_cannot_be_modified() {
    let temporary = setup();

    let database = Database::open(temporary.path().join("ucs.db"))
        .await
        .unwrap();

    let original_key = vec![1u8; 32];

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
    .bind(&original_key)
    .bind(0i64)
    .execute(database.pool())
    .await
    .unwrap();

    let update = sqlx::query(
        r#"
        UPDATE identities
        SET public_key = ?
        WHERE address = ?
        "#,
    )
    .bind(vec![2u8; 32])
    .bind("alice.com")
    .execute(database.pool())
    .await;

    assert!(update.is_err());

    let delete = sqlx::query("DELETE FROM identities WHERE address = ?")
        .bind("alice.com")
        .execute(database.pool())
        .await;

    assert!(delete.is_err());

    let replace = sqlx::query(
        r#"
        INSERT OR REPLACE INTO identities (
            address,
            public_key,
            created_at
        )
        VALUES (?, ?, ?)
        "#,
    )
    .bind("alice.com")
    .bind(vec![3u8; 32])
    .bind(1i64)
    .execute(database.pool())
    .await;

    assert!(replace.is_err());

    let stored_key: Vec<u8> = sqlx::query_scalar(
        r#"
            SELECT public_key
            FROM identities
            WHERE address = ?
            "#,
    )
    .bind("alice.com")
    .fetch_one(database.pool())
    .await
    .unwrap();

    assert_eq!(stored_key, original_key);

    database.close().await;
}
