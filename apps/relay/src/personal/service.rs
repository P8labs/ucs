#[cfg(target_os = "linux")]
use std::sync::Arc;

#[cfg(target_os = "linux")]
use tokio::sync::RwLock;

#[cfg(target_os = "linux")]
use crate::plugins::PluginManager;

use super::{PersonalEventHub, accounts::AccountManager};

#[cfg(target_os = "linux")]
pub type SharedPluginManager = Arc<RwLock<PluginManager>>;

#[cfg(target_os = "linux")]
use ucs_storage::accounts::AccountRepository;

#[derive(Clone)]
pub struct PersonalService {
    events: PersonalEventHub,

    accounts: AccountManager,

    #[cfg(target_os = "linux")]
    plugins: Option<SharedPluginManager>,
}

impl PersonalService {
    pub fn new() -> Self {
        Self {
            events: PersonalEventHub::new(),

            accounts: AccountManager::new(),

            #[cfg(target_os = "linux")]
            plugins: None,
        }
    }

    #[cfg(target_os = "linux")]
    pub async fn persistent(repository: AccountRepository) -> anyhow::Result<Self> {
        let accounts = AccountManager::persistent(repository).await?;

        Ok(Self {
            events: PersonalEventHub::new(),
            accounts,
            plugins: None,
        })
    }

    #[cfg(target_os = "linux")]
    pub fn attach_plugins(&mut self, plugins: SharedPluginManager) {
        self.plugins = Some(plugins);
    }

    #[cfg(target_os = "linux")]
    pub async fn recover_plugin_accounts(&self, plugin_id: &str, instance_id: uuid::Uuid) {
        super::accounts::recovery::recover_plugin(self, plugin_id, instance_id).await;
    }
    pub fn events(&self) -> &PersonalEventHub {
        &self.events
    }

    pub(crate) fn accounts(&self) -> &AccountManager {
        &self.accounts
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn plugins(&self) -> Option<&SharedPluginManager> {
        self.plugins.as_ref()
    }
}

impl Default for PersonalService {
    fn default() -> Self {
        Self::new()
    }
}
