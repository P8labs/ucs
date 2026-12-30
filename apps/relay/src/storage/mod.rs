mod path;

use anyhow::{Context, Result};

use ucs_storage::{Database, IdentityRegistry};

pub struct RelayStorage {
    database: Database,
    identities: IdentityRegistry,
}

impl RelayStorage {
    pub async fn open() -> Result<Self> {
        let path = path::database_path().context("Unable to initialize relay storage path")?;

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
        })
    }

    pub fn identities(&self) -> &IdentityRegistry {
        &self.identities
    }

    pub async fn close(&self) {
        self.database.close().await;
    }
}
