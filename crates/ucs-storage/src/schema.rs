use sqlx::SqlitePool;

use crate::{StorageError, StorageResult};

pub const SCHEMA_VERSION: i64 = 1;

const CREATE_IDENTITIES: &str = r#"
    CREATE TABLE identities (
        address TEXT NOT NULL PRIMARY KEY
            CHECK (
                length(address) BETWEEN 1 AND 253
                AND address = lower(address)
            ),

        public_key BLOB NOT NULL
            CHECK (length(public_key) = 32),

        created_at INTEGER NOT NULL
            CHECK (created_at >= 0)
    ) STRICT, WITHOUT ROWID
"#;

const PREVENT_IDENTITY_UPDATE: &str = r#"
    CREATE TRIGGER identities_prevent_update
    BEFORE UPDATE ON identities
    BEGIN
        SELECT RAISE(
            ABORT,
            'identity bindings are immutable'
        );
    END
"#;

const PREVENT_IDENTITY_DELETE: &str = r#"
    CREATE TRIGGER identities_prevent_delete
    BEFORE DELETE ON identities
    BEGIN
        SELECT RAISE(
            ABORT,
            'identity bindings cannot be deleted'
        );
    END
"#;

pub(crate) async fn initialize(pool: &SqlitePool) -> StorageResult<()> {
    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;

    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *transaction)
        .await?;

    match version {
        0 => {
            let existing_objects: i64 = sqlx::query_scalar(
                r#"
                    SELECT COUNT(*)
                    FROM sqlite_schema
                    WHERE name NOT LIKE 'sqlite_%'
                    "#,
            )
            .fetch_one(&mut *transaction)
            .await?;

            if existing_objects != 0 {
                return Err(StorageError::InvalidSchema);
            }

            sqlx::query(CREATE_IDENTITIES)
                .execute(&mut *transaction)
                .await?;

            sqlx::query(PREVENT_IDENTITY_UPDATE)
                .execute(&mut *transaction)
                .await?;

            sqlx::query(PREVENT_IDENTITY_DELETE)
                .execute(&mut *transaction)
                .await?;

            sqlx::query("PRAGMA user_version = 1")
                .execute(&mut *transaction)
                .await?;
        }

        SCHEMA_VERSION => {}

        other => {
            return Err(StorageError::UnsupportedSchemaVersion(other));
        }
    }

    let required_objects: i64 = sqlx::query_scalar(
        r#"
            SELECT COUNT(*)
            FROM sqlite_schema
            WHERE
                (
                    type = 'table'
                    AND name = 'identities'
                )
                OR
                (
                    type = 'trigger'
                    AND tbl_name = 'identities'
                    AND name IN (
                        'identities_prevent_update',
                        'identities_prevent_delete'
                    )
                )
            "#,
    )
    .fetch_one(&mut *transaction)
    .await?;

    if required_objects != 3 {
        return Err(StorageError::InvalidSchema);
    }

    transaction.commit().await?;

    Ok(())
}
