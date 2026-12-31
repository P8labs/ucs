use std::{collections::HashMap, sync::Arc};

use tokio::sync::RwLock;

use ucs_models::{Account, AccountStatus, Capability};

use ucs_storage::accounts::{AccountRepository, DesiredState, StoredAccount};

use uuid::Uuid;

use crate::personal::accounts::guard::{AccountOperationGuard, OperationRegistry};

use super::{
    error::{AccountError, AccountResult},
    validation::{normalize_display_name, validate_plugin_id},
};

const MAX_ACCOUNTS: usize = 64;

#[derive(Debug, Clone)]
struct ManagedAccount {
    account: Account,
    desired_state: DesiredState,
}

#[derive(Debug, Clone, Default)]
pub struct AccountManager {
    accounts: Arc<RwLock<HashMap<Uuid, ManagedAccount>>>,
    operations: OperationRegistry,
    repository: Option<AccountRepository>,
}

impl AccountManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn persistent(repository: AccountRepository) -> AccountResult<Self> {
        let stored = repository.list().await.map_err(|_| AccountError::Storage)?;

        if stored.len() > MAX_ACCOUNTS {
            return Err(AccountError::CapacityReached);
        }

        let mut accounts = HashMap::new();

        for record in stored {
            validate_plugin_id(&record.plugin_id)?;

            normalize_display_name(&record.display_name)?;

            if record.id.is_nil() {
                return Err(AccountError::Storage);
            }

            let desired_state = record.desired_state;
            let account = record.into_account();

            let previous = accounts.insert(
                account.id,
                ManagedAccount {
                    account,
                    desired_state,
                },
            );

            if previous.is_some() {
                return Err(AccountError::IdentifierCollision);
            }
        }

        tracing::info!(accounts = accounts.len(), "Persistent accounts loaded");

        Ok(Self {
            accounts: Arc::new(RwLock::new(accounts)),
            operations: OperationRegistry::default(),
            repository: Some(repository),
        })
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

        let desired_state = DesiredState::Connected;

        if let Some(repository) = &self.repository {
            let stored = StoredAccount::from_account(&account, desired_state);

            repository
                .insert(&stored)
                .await
                .map_err(|_| AccountError::Storage)?;
        }

        accounts.insert(
            account_id,
            ManagedAccount {
                account: account.clone(),
                desired_state,
            },
        );

        Ok(account)
    }

    pub async fn get(&self, account_id: Uuid) -> AccountResult<Account> {
        self.accounts
            .read()
            .await
            .get(&account_id)
            .map(|entry| entry.account.clone())
            .ok_or(AccountError::NotFound)
    }

    pub async fn list(&self) -> Vec<Account> {
        let mut accounts: Vec<_> = self
            .accounts
            .read()
            .await
            .values()
            .map(|entry| entry.account.clone())
            .collect();

        accounts.sort_by(|a, b| {
            a.plugin_id
                .cmp(&b.plugin_id)
                .then_with(|| a.display_name.cmp(&b.display_name))
                .then_with(|| a.id.cmp(&b.id))
        });

        accounts
    }

    #[cfg(test)]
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

    pub async fn apply_plugin_update(
        &self,
        plugin_id: &str,
        account_id: Uuid,
        status: AccountStatus,
        external_id: Option<String>,
    ) -> AccountResult<Option<Account>> {
        let mut accounts = self.accounts.write().await;

        let entry = accounts
            .get_mut(&account_id)
            .ok_or(AccountError::NotFound)?;

        if entry.account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        match entry.desired_state {
            DesiredState::Removing => {
                return Ok(None);
            }

            DesiredState::Disconnected => {
                if status != AccountStatus::Disconnected {
                    return Ok(None);
                }
            }

            DesiredState::Connected => {}
        }

        let mut updated = entry.account.clone();

        updated.status = status;

        if let Some(external_id) = external_id {
            updated.external_id = Some(external_id);
        }

        if updated.status == entry.account.status
            && updated.external_id == entry.account.external_id
        {
            return Ok(None);
        }

        if updated.external_id != entry.account.external_id
            && let Some(repository) = &self.repository
        {
            let stored = StoredAccount::from_account(&updated, entry.desired_state);

            repository
                .update(&stored)
                .await
                .map_err(|_| AccountError::Storage)?;
        }

        entry.account = updated.clone();

        Ok(Some(updated))
    }

    pub async fn begin_operation(&self, account_id: Uuid) -> AccountResult<AccountOperationGuard> {
        let guard = self.operations.acquire(account_id)?;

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

        let entry = accounts
            .get_mut(&account_id)
            .ok_or(AccountError::NotFound)?;

        if entry.account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        entry.account.status = status;

        Ok(entry.account.clone())
    }

    pub async fn update_status_if(
        &self,
        plugin_id: &str,
        account_id: Uuid,
        expected: AccountStatus,
        status: AccountStatus,
    ) -> AccountResult<Option<Account>> {
        let mut accounts = self.accounts.write().await;

        let entry = accounts
            .get_mut(&account_id)
            .ok_or(AccountError::NotFound)?;

        if entry.account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        if entry.account.status != expected {
            return Ok(None);
        }

        if entry.account.status == status {
            return Ok(None);
        }

        entry.account.status = status;

        Ok(Some(entry.account.clone()))
    }

    pub async fn set_desired_state(
        &self,
        plugin_id: &str,
        account_id: Uuid,
        desired_state: DesiredState,
    ) -> AccountResult<()> {
        let mut accounts = self.accounts.write().await;

        let entry = accounts
            .get_mut(&account_id)
            .ok_or(AccountError::NotFound)?;

        if entry.account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        if entry.desired_state == DesiredState::Removing && desired_state != DesiredState::Removing
        {
            return Err(AccountError::RemovalPending);
        }

        if entry.desired_state == desired_state {
            return Ok(());
        }

        if let Some(repository) = &self.repository {
            let stored = StoredAccount::from_account(&entry.account, desired_state);

            repository
                .update(&stored)
                .await
                .map_err(|_| AccountError::Storage)?;
        }

        entry.desired_state = desired_state;

        Ok(())
    }

    pub async fn desired_state(&self, account_id: Uuid) -> AccountResult<DesiredState> {
        self.accounts
            .read()
            .await
            .get(&account_id)
            .map(|entry| entry.desired_state)
            .ok_or(AccountError::NotFound)
    }

    pub async fn recovery_candidates_for(&self, plugin_id: &str) -> Vec<(Uuid, DesiredState)> {
        let accounts = self.accounts.read().await;

        let mut candidates: Vec<_> = accounts
            .values()
            .filter(|entry| entry.account.plugin_id == plugin_id)
            .filter_map(|entry| match entry.desired_state {
                DesiredState::Connected | DesiredState::Removing => {
                    Some((entry.account.id, entry.desired_state))
                }

                DesiredState::Disconnected => None,
            })
            .collect();

        candidates.sort_by_key(|(id, _)| *id);

        candidates
    }

    pub async fn invalidate_plugin(&self, plugin_id: &str) -> Vec<Account> {
        let mut accounts = self.accounts.write().await;

        let mut updated = Vec::new();

        for entry in accounts.values_mut() {
            if entry.account.plugin_id != plugin_id {
                continue;
            }

            let status = match entry.desired_state {
                DesiredState::Connected => AccountStatus::Reconnecting,

                DesiredState::Disconnected | DesiredState::Removing => AccountStatus::Disconnected,
            };

            if entry.account.status == status {
                continue;
            }

            entry.account.status = status;

            updated.push(entry.account.clone());
        }

        updated.sort_by_key(|account| account.id);

        updated
    }

    pub async fn remove(&self, plugin_id: &str, account_id: Uuid) -> AccountResult<Account> {
        let mut accounts = self.accounts.write().await;

        let entry = accounts.get(&account_id).ok_or(AccountError::NotFound)?;

        if entry.account.plugin_id != plugin_id {
            return Err(AccountError::PluginMismatch);
        }

        if let Some(repository) = &self.repository {
            repository
                .remove(plugin_id, account_id)
                .await
                .map_err(|_| AccountError::Storage)?;
        }

        accounts
            .remove(&account_id)
            .map(|entry| entry.account)
            .ok_or(AccountError::NotFound)
    }

    #[cfg(test)]
    pub async fn count(&self) -> usize {
        self.accounts.read().await.len()
    }
}

#[cfg(test)]
mod event_tests {
    use super::*;

    const PLUGIN_ID: &str = "org.ucs.echo";

    async fn setup() -> (AccountManager, Account) {
        let manager = AccountManager::new();

        let account = manager.create(PLUGIN_ID, "Echo", Vec::new()).await.unwrap();

        (manager, account)
    }

    #[tokio::test]
    async fn applies_plugin_account_update() {
        let (manager, account) = setup().await;

        let updated = manager
            .apply_plugin_update(
                PLUGIN_ID,
                account.id,
                AccountStatus::Connected,
                Some("external-123".into()),
            )
            .await
            .unwrap()
            .unwrap();

        assert_eq!(updated.status, AccountStatus::Connected);

        assert_eq!(updated.external_id.as_deref(), Some("external-123"));

        assert_eq!(manager.get(account.id).await.unwrap(), updated);
    }

    #[tokio::test]
    async fn rejects_cross_plugin_update() {
        let (manager, account) = setup().await;

        let result = manager
            .apply_plugin_update("org.ucs.other", account.id, AccountStatus::Connected, None)
            .await;

        assert!(matches!(result, Err(AccountError::PluginMismatch)));
    }

    #[tokio::test]
    async fn ignores_duplicate_update() {
        let (manager, account) = setup().await;

        let result = manager
            .apply_plugin_update(PLUGIN_ID, account.id, AccountStatus::Disconnected, None)
            .await
            .unwrap();

        assert!(result.is_none());
    }

    #[tokio::test]
    async fn ignores_connection_after_disconnect_intent() {
        let (manager, account) = setup().await;

        manager
            .set_desired_state(PLUGIN_ID, account.id, DesiredState::Disconnected)
            .await
            .unwrap();

        let result = manager
            .apply_plugin_update(PLUGIN_ID, account.id, AccountStatus::Connected, None)
            .await
            .unwrap();

        assert!(result.is_none());
    }

    #[tokio::test]
    async fn ignores_updates_during_removal() {
        let (manager, account) = setup().await;

        manager
            .set_desired_state(PLUGIN_ID, account.id, DesiredState::Removing)
            .await
            .unwrap();

        let result = manager
            .apply_plugin_update(
                PLUGIN_ID,
                account.id,
                AccountStatus::Connected,
                Some("external-123".into()),
            )
            .await
            .unwrap();

        assert!(result.is_none());
    }

    #[tokio::test]
    async fn removed_account_cannot_be_recreated() {
        let (manager, account) = setup().await;

        manager.remove(PLUGIN_ID, account.id).await.unwrap();

        let result = manager
            .apply_plugin_update(PLUGIN_ID, account.id, AccountStatus::Connected, None)
            .await;

        assert!(matches!(result, Err(AccountError::NotFound)));
    }

    #[tokio::test]
    async fn preserves_newer_connection_status() {
        let (manager, account) = setup().await;

        manager
            .update_status(PLUGIN_ID, account.id, AccountStatus::Connecting)
            .await
            .unwrap();

        manager
            .apply_plugin_update(PLUGIN_ID, account.id, AccountStatus::Connected, None)
            .await
            .unwrap();

        let result = manager
            .update_status_if(
                PLUGIN_ID,
                account.id,
                AccountStatus::Connecting,
                AccountStatus::Error,
            )
            .await
            .unwrap();

        assert!(result.is_none());

        assert_eq!(
            manager.get(account.id).await.unwrap().status,
            AccountStatus::Connected
        );
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    const PLUGIN: &str = "org.ucs.echo";
    const OTHER: &str = "org.ucs.other";

    #[tokio::test]
    async fn invalidates_connected_accounts() {
        let manager = AccountManager::new();

        let account = manager.create(PLUGIN, "Echo", vec![]).await.unwrap();

        manager
            .update_status(PLUGIN, account.id, AccountStatus::Connected)
            .await
            .unwrap();

        let updated = manager.invalidate_plugin(PLUGIN).await;

        assert_eq!(updated.len(), 1);

        assert_eq!(updated[0].status, AccountStatus::Reconnecting);

        assert_eq!(
            manager.desired_state(account.id).await.unwrap(),
            DesiredState::Connected
        );
    }

    #[tokio::test]
    async fn invalidation_is_plugin_scoped() {
        let manager = AccountManager::new();

        let account = manager.create(OTHER, "Other", vec![]).await.unwrap();

        manager
            .update_status(OTHER, account.id, AccountStatus::Connected)
            .await
            .unwrap();

        manager.invalidate_plugin(PLUGIN).await;

        assert_eq!(
            manager.get(account.id).await.unwrap().status,
            AccountStatus::Connected
        );
    }

    #[tokio::test]
    async fn disconnected_accounts_are_not_recovered() {
        let manager = AccountManager::new();

        let account = manager.create(PLUGIN, "Echo", vec![]).await.unwrap();

        manager
            .set_desired_state(PLUGIN, account.id, DesiredState::Disconnected)
            .await
            .unwrap();

        manager.invalidate_plugin(PLUGIN).await;

        assert!(manager.recovery_candidates_for(PLUGIN).await.is_empty());

        assert_eq!(
            manager.get(account.id).await.unwrap().status,
            AccountStatus::Disconnected
        );
    }

    #[tokio::test]
    async fn pending_removal_survives_invalidation() {
        let manager = AccountManager::new();

        let account = manager.create(PLUGIN, "Echo", vec![]).await.unwrap();

        manager
            .set_desired_state(PLUGIN, account.id, DesiredState::Removing)
            .await
            .unwrap();

        manager.invalidate_plugin(PLUGIN).await;

        assert_eq!(
            manager.recovery_candidates_for(PLUGIN).await,
            vec![(account.id, DesiredState::Removing)]
        );
    }

    #[tokio::test]
    async fn recovery_candidates_are_plugin_scoped() {
        let manager = AccountManager::new();

        let account = manager.create(PLUGIN, "Echo", vec![]).await.unwrap();

        manager.create(OTHER, "Other", vec![]).await.unwrap();

        assert_eq!(
            manager.recovery_candidates_for(PLUGIN).await,
            vec![(account.id, DesiredState::Connected)]
        );
    }

    #[tokio::test]
    async fn duplicate_invalidation_is_suppressed() {
        let manager = AccountManager::new();

        manager.create(PLUGIN, "Echo", vec![]).await.unwrap();

        assert_eq!(manager.invalidate_plugin(PLUGIN).await.len(), 1);

        assert!(manager.invalidate_plugin(PLUGIN).await.is_empty());
    }
}
