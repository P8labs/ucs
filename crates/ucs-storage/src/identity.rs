use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::VerifyingKey;

use crate::{Database, StorageError, StorageResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationOutcome {
    Registered,
    Verified,
    KeyMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityRecord {
    pub address: String,
    pub public_key: [u8; 32],
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct IdentityRegistry {
    database: Database,
}

fn validate_address(address: &str) -> StorageResult<()> {
    if address.is_empty() || address.len() > 253 {
        return Err(StorageError::InvalidAddress);
    }

    let valid = address.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    });

    if !valid {
        return Err(StorageError::InvalidAddress);
    }

    Ok(())
}

fn validate_public_key(public_key: &[u8; 32]) -> StorageResult<()> {
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| StorageError::InvalidPublicKey)?;

    if key.is_weak() {
        return Err(StorageError::InvalidPublicKey);
    }

    Ok(())
}

fn current_timestamp() -> StorageResult<i64> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StorageError::InvalidSystemTime)?;

    i64::try_from(duration.as_millis()).map_err(|_| StorageError::InvalidSystemTime)
}

impl IdentityRegistry {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    /// Register or verify an already authenticated identity.
    ///
    /// The caller must verify proof of private-key
    /// possession before invoking this method.
    pub async fn register_or_verify(
        &self,
        address: &str,
        public_key: &[u8; 32],
    ) -> StorageResult<RegistrationOutcome> {
        validate_address(address)?;
        validate_public_key(public_key)?;

        let created_at = current_timestamp()?;

        let mut transaction = self.database.pool().begin_with("BEGIN IMMEDIATE").await?;

        let result = sqlx::query(
            r#"
            INSERT INTO identities (
                address,
                public_key,
                created_at
            )
            VALUES (?, ?, ?)
            ON CONFLICT(address) DO NOTHING
            "#,
        )
        .bind(address)
        .bind(public_key.as_slice())
        .bind(created_at)
        .execute(&mut *transaction)
        .await?;

        let outcome = if result.rows_affected() == 1 {
            RegistrationOutcome::Registered
        } else {
            let stored_key: Vec<u8> = sqlx::query_scalar(
                r#"
                    SELECT public_key
                    FROM identities
                    WHERE address = ?
                    "#,
            )
            .bind(address)
            .fetch_one(&mut *transaction)
            .await?;

            let stored_key: [u8; 32] = stored_key
                .try_into()
                .map_err(|_| StorageError::InvalidIdentityRecord)?;

            validate_public_key(&stored_key).map_err(|_| StorageError::InvalidIdentityRecord)?;

            if &stored_key == public_key {
                RegistrationOutcome::Verified
            } else {
                RegistrationOutcome::KeyMismatch
            }
        };

        transaction.commit().await?;

        Ok(outcome)
    }

    pub async fn lookup(&self, address: &str) -> StorageResult<Option<IdentityRecord>> {
        validate_address(address)?;

        let row: Option<(String, Vec<u8>, i64)> = sqlx::query_as(
            r#"
            SELECT
                address,
                public_key,
                created_at
            FROM identities
            WHERE address = ?
            "#,
        )
        .bind(address)
        .fetch_optional(self.database.pool())
        .await?;

        let Some((address, public_key, created_at)) = row else {
            return Ok(None);
        };

        let public_key: [u8; 32] = public_key
            .try_into()
            .map_err(|_| StorageError::InvalidIdentityRecord)?;

        validate_address(&address).map_err(|_| StorageError::InvalidIdentityRecord)?;

        validate_public_key(&public_key).map_err(|_| StorageError::InvalidIdentityRecord)?;

        if created_at < 0 {
            return Err(StorageError::InvalidIdentityRecord);
        }

        Ok(Some(IdentityRecord {
            address,
            public_key,
            created_at,
        }))
    }

    pub async fn count(&self) -> StorageResult<u64> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM identities")
            .fetch_one(self.database.pool())
            .await?;

        u64::try_from(count).map_err(|_| StorageError::InvalidIdentityRecord)
    }
}
