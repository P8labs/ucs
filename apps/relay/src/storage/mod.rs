pub(crate) mod path;

#[cfg(target_os = "linux")]
pub(crate) mod unlock;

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
        let data_path = path::data_path().context("Unable to resolve relay data directory")?;

        path::initialize_directory(&data_path)
            .context("Unable to initialize relay data directory")?;

        #[cfg(target_os = "linux")]
        let cipher = match mode {
            RelayMode::Personal => Some(
                unlock::unlock(&data_path)
                    .await
                    .context("Unable to unlock personal storage")?,
            ),

            RelayMode::Public => None,
        };

        #[cfg(not(target_os = "linux"))]
        anyhow::ensure!(mode != RelayMode::Personal, "Personal mode requires Linux");

        let database_path =
            path::database_path(&data_path).context("Unable to initialize relay database path")?;

        let database = Database::open(&database_path)
            .await
            .context("Unable to open relay database")?;

        database
            .integrity_check()
            .await
            .context("Relay database integrity check failed")?;

        let identities = IdentityRegistry::new(database.clone());
        let registered = identities.count().await?;

        tracing::info!(
            path = %database_path.display(),
            schema_version = database.schema_version().await?,
            registered_identities = registered,
            "Relay storage initialized"
        );

        Ok(Self {
            database,
            identities,

            #[cfg(target_os = "linux")]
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
    pub fn account_repository(&self) -> Option<ucs_storage::accounts::AccountRepository> {
        self.cipher.as_ref().map(|cipher| {
            ucs_storage::accounts::AccountRepository::new(
                self.database.pool().clone(),
                cipher.clone(),
            )
        })
    }
}
