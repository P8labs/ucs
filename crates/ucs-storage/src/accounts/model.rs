use serde::{Deserialize, Serialize};
use uuid::Uuid;

use ucs_models::{Account, AccountStatus, Capability};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesiredState {
    Connected,
    Disconnected,
    Removing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccount {
    pub id: Uuid,
    pub plugin_id: String,
    pub display_name: String,
    pub external_id: Option<String>,
    pub capabilities: Vec<Capability>,
    pub desired_state: DesiredState,
}

impl StoredAccount {
    pub fn from_account(account: &Account, desired_state: DesiredState) -> Self {
        Self {
            id: account.id,
            plugin_id: account.plugin_id.clone(),
            display_name: account.display_name.clone(),
            external_id: account.external_id.clone(),
            capabilities: account.capabilities.clone(),
            desired_state,
        }
    }

    pub fn into_account(self) -> Account {
        Account {
            id: self.id,
            plugin_id: self.plugin_id,
            display_name: self.display_name,
            external_id: self.external_id,
            capabilities: self.capabilities,
            status: AccountStatus::Disconnected,
        }
    }
}
