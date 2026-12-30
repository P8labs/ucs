use sqlx::{Row, SqlitePool};
use thiserror::Error;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::encryption::{EncryptionContext, EncryptionError, StorageCipher};

use super::model::StoredAccount;

const NAMESPACE: &str = "accounts";

#[derive(Debug, Error)]
pub enum AccountRepositoryError {
    #[error("Account database operation failed")]
    Database(#[from] sqlx::Error),

    #[error("Account encryption operation failed")]
    Encryption(#[from] EncryptionError),

    #[error("Account serialization failed")]
    Serialization,

    #[error("Invalid stored account")]
    InvalidAccount,

    #[error("Account not found")]
    NotFound,
}

pub type RepositoryResult<T> = Result<T, AccountRepositoryError>;

#[derive(Debug, Clone)]
pub struct AccountRepository {
    pool: SqlitePool,
    cipher: StorageCipher,
}

impl AccountRepository {
    pub fn new(pool: SqlitePool, cipher: StorageCipher) -> Self {
        Self { pool, cipher }
    }

    fn encode(&self, account: &StoredAccount) -> RepositoryResult<Vec<u8>> {
        if account.id.is_nil() || account.plugin_id.is_empty() || account.plugin_id.len() > 253 {
            return Err(AccountRepositoryError::InvalidAccount);
        }

        let mut plaintext = Zeroizing::new(Vec::new());

        ciborium::into_writer(account, &mut *plaintext)
            .map_err(|_| AccountRepositoryError::Serialization)?;

        let context = EncryptionContext::new(NAMESPACE, account.id.as_bytes())?;

        Ok(self.cipher.encrypt(&context, &plaintext)?)
    }

    fn decode(
        &self,
        id: Uuid,
        plugin_id: &str,
        encrypted: &[u8],
    ) -> RepositoryResult<StoredAccount> {
        let context = EncryptionContext::new(NAMESPACE, id.as_bytes())?;

        let plaintext = self.cipher.decrypt(&context, encrypted)?;

        let mut reader = plaintext.as_slice();

        let account: StoredAccount = ciborium::from_reader(&mut reader)
            .map_err(|_| AccountRepositoryError::Serialization)?;

        if !reader.is_empty() || account.id != id || account.plugin_id != plugin_id {
            return Err(AccountRepositoryError::InvalidAccount);
        }

        Ok(account)
    }
}

impl AccountRepository {
    pub async fn insert(&self, account: &StoredAccount) -> RepositoryResult<()> {
        let encrypted = self.encode(account)?;

        sqlx::query(
            "INSERT INTO accounts
             (id, plugin_id, encrypted_data)
             VALUES (?, ?, ?)",
        )
        .bind(account.id.as_bytes().as_slice())
        .bind(&account.plugin_id)
        .bind(encrypted)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update(&self, account: &StoredAccount) -> RepositoryResult<()> {
        let encrypted = self.encode(account)?;

        let result = sqlx::query(
            "UPDATE accounts
             SET encrypted_data = ?
             WHERE id = ? AND plugin_id = ?",
        )
        .bind(encrypted)
        .bind(account.id.as_bytes().as_slice())
        .bind(&account.plugin_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() != 1 {
            return Err(AccountRepositoryError::NotFound);
        }

        Ok(())
    }
}

impl AccountRepository {
    pub async fn get(&self, id: Uuid) -> RepositoryResult<StoredAccount> {
        let row = sqlx::query(
            "SELECT plugin_id, encrypted_data
             FROM accounts WHERE id = ?",
        )
        .bind(id.as_bytes().as_slice())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AccountRepositoryError::NotFound)?;

        let plugin_id: String = row.try_get("plugin_id")?;

        let encrypted: Vec<u8> = row.try_get("encrypted_data")?;

        self.decode(id, &plugin_id, &encrypted)
    }

    pub async fn list(&self) -> RepositoryResult<Vec<StoredAccount>> {
        let rows = sqlx::query(
            "SELECT id, plugin_id, encrypted_data
             FROM accounts
             ORDER BY plugin_id, id
             LIMIT 65",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.len() > 64 {
            return Err(AccountRepositoryError::InvalidAccount);
        }

        let mut accounts = Vec::with_capacity(rows.len());

        for row in rows {
            let id: Vec<u8> = row.try_get("id")?;

            let id = Uuid::from_slice(&id).map_err(|_| AccountRepositoryError::InvalidAccount)?;

            let plugin_id: String = row.try_get("plugin_id")?;

            let encrypted: Vec<u8> = row.try_get("encrypted_data")?;

            accounts.push(self.decode(id, &plugin_id, &encrypted)?);
        }

        Ok(accounts)
    }
}

impl AccountRepository {
    pub async fn remove(&self, plugin_id: &str, id: Uuid) -> RepositoryResult<()> {
        let result = sqlx::query(
            "DELETE FROM accounts
             WHERE id = ? AND plugin_id = ?",
        )
        .bind(id.as_bytes().as_slice())
        .bind(plugin_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() != 1 {
            return Err(AccountRepositoryError::NotFound);
        }

        Ok(())
    }
}
