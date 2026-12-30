#[cfg(target_os = "linux")]
use std::sync::Arc;

#[cfg(target_os = "linux")]
use tokio::sync::RwLock;

#[cfg(target_os = "linux")]
use crate::plugins::PluginManager;

use super::{PersonalEventHub, accounts::AccountManager};

#[cfg(target_os = "linux")]
pub type SharedPluginManager = Arc<RwLock<PluginManager>>;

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
    pub fn with_plugins(plugins: SharedPluginManager) -> Self {
        Self {
            plugins: Some(plugins),

            ..Self::new()
        }
    }

    pub fn events(&self) -> &PersonalEventHub {
        &self.events
    }

    pub(super) fn accounts(&self) -> &AccountManager {
        &self.accounts
    }

    #[cfg(target_os = "linux")]
    pub(super) fn plugins(&self) -> Option<&SharedPluginManager> {
        self.plugins.as_ref()
    }
}

impl Default for PersonalService {
    fn default() -> Self {
        Self::new()
    }
}
