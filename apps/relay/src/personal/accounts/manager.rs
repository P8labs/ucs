use std::{collections::HashMap, sync::Arc};

use tokio::sync::RwLock;

use ucs_models::{Account, AccountStatus, Capability};

use uuid::Uuid;

use crate::personal::accounts::guard::{AccountOperationGuard, OperationRegistry};

use super::{
    error::{AccountError, AccountResult},
    validation::{normalize_display_name, validate_plugin_id},
};

const MAX_ACCOUNTS: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct AccountManager {
    accounts: Arc<RwLock<HashMap<Uuid, Account>>>,
    operations: OperationRegistry,
}

impl AccountManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn create(
        &self,
        plugin_id: &str,
        display_name: &str,
        capabilities: Vec<Capability>,
    ) -> AccountResult<Account> {
        validate_plugin_id(plugin_id)?;

        let display_name = normalize_display_name(display_name)?;

        let mut accounts = self.accounts.write().await;

        if accounts.len() >= MAX_ACCOUNTS {
            return Err(AccountError::CapacityReached);
        }

        let account_id = Uuid::new_v4();

        if accounts.contains_key(&account_id) {
            return Err(AccountError::IdentifierCollision);
        }

        let mut unique_capabilities = Vec::new();

        for capability in capabilities {
            if !unique_capabilities.contains(&capability) {
                unique_capabilities.push(capability);
            }
        }

        let account = Account {
            id: account_id,
            plugin_id: plugin_id.to_owned(),
            display_name,
            external_id: None,
            status: AccountStatus::Disconnected,
            capabilities: unique_capabilities,
        };

        accounts.insert(account_id, account.clone());

        Ok(account)
    }

    pub async fn get(&self, account_id: Uuid) -> AccountResult<Account> {
        self.accounts
            .read()
            .await
            .get(&account_id)
            .cloned()
            .ok_or(AccountError::NotFound)
    }

    pub async fn list(&self) -> Vec<Account> {
        let mut accounts: Vec<_> = self.accounts.read().await.values().cloned().collect();

        accounts.sort_by(|a, b| {
            a.plugin_id
                .cmp(&b.plugin_id)
                .then_with(|| a.display_name.cmp(&b.display_name))
                .then_with(|| a.id.cmp(&b.id))
        });

        accounts
    }

    pub async fn get_for_plugin(
        &self,
        plugin_id: &str,
        account_id: Uuid,
    ) -> AccountResult<Account> {
        let account = self.get(account_id).await?;

        if account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        Ok(account)
    }

    pub async fn begin_operation(&self, account_id: Uuid) -> AccountResult<AccountOperationGuard> {
        let guard = self.operations.acquire(account_id)?;

        // Validate existence after acquiring the guard.
        self.get(account_id).await?;

        Ok(guard)
    }

    pub async fn update_status(
        &self,
        plugin_id: &str,
        account_id: Uuid,
        status: AccountStatus,
    ) -> AccountResult<Account> {
        let mut accounts = self.accounts.write().await;

        let account = accounts
            .get_mut(&account_id)
            .ok_or(AccountError::NotFound)?;

        if account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        account.status = status;

        Ok(account.clone())
    }

    pub async fn remove(&self, plugin_id: &str, account_id: Uuid) -> AccountResult<Account> {
        let mut accounts = self.accounts.write().await;

        let account = accounts.get(&account_id).ok_or(AccountError::NotFound)?;

        if account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        accounts.remove(&account_id).ok_or(AccountError::NotFound)
    }
    #[cfg(test)]
    pub async fn count(&self) -> usize {
        self.accounts.read().await.len()
    }
}
