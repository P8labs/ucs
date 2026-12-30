pub mod path;

#[cfg(target_os = "linux")]
pub mod unlock;
use anyhow::{Context, Result};

use ucs_protocol::RelayMode;
#[cfg(target_os = "linux")]
use ucs_storage::encryption::StorageCipher;

use ucs_storage::{Database, IdentityRegistry};

pub struct RelayStorage {
    database: Database,
    identities: IdentityRegistry,

    #[cfg(target_os = "linux")]
    cipher: Option<StorageCipher>,
}

impl RelayStorage {
    pub async fn open(mode: RelayMode) -> Result<Self> {
        let data_path = path::data_path()?;
        let path = path::database_path().context("Unable to initialize relay storage path")?;

        #[cfg(target_os = "linux")]
        let cipher = match mode {
            RelayMode::Personal => Some(unlock::unlock(&data_path).await?),
            RelayMode::Public => None,
        };

        let database = Database::open(&path)
            .await
            .context("Unable to open relay database")?;

        database
            .integrity_check()
            .await
            .context("Relay database integrity check failed")?;
        let identities = IdentityRegistry::new(database.clone());
        let registered = identities.count().await?;

        tracing::info!(
            path = %path.display(),
            schema_version =
                database.schema_version().await?,
            registered_identities = registered,
            "Relay storage initialized"
        );

        Ok(Self {
            database,
            identities,
            cipher,
        })
    }

    pub fn identities(&self) -> &IdentityRegistry {
        &self.identities
    }

    pub async fn close(&self) {
        self.database.close().await;
    }

    #[cfg(target_os = "linux")]
    pub fn cipher(&self) -> Option<&StorageCipher> {
        self.cipher.as_ref()
    }
}
