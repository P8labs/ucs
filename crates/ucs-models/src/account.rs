use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::capability::Capability;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Disconnected,
    Connecting,
    AuthenticationRequired,
    Connected,
    Reconnecting,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,

    pub plugin_id: String,

    pub display_name: String,

    pub external_id: Option<String>,

    pub status: AccountStatus,

    pub capabilities: Vec<Capability>,
}

impl Account {
    pub fn new(plugin_id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            plugin_id: plugin_id.into(),
            display_name: display_name.into(),
            external_id: None,
            status: AccountStatus::Disconnected,
            capabilities: Vec::new(),
        }
    }

    pub fn supports(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    pub fn is_connected(&self) -> bool {
        self.status == AccountStatus::Connected
    }
}
