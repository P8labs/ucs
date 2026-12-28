use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use ucs_models::Capability;

use crate::{RuntimeError, RuntimeResult, manifest::PluginManifest};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PermissionGrant {
    pub network: bool,

    pub persistent_storage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginApproval {
    pub plugin_id: String,

    pub plugin_version: String,

    pub permissions: PermissionGrant,

    pub capabilities: HashSet<Capability>,
}

impl PluginApproval {
    pub fn denied(manifest: &PluginManifest) -> Self {
        Self {
            plugin_id: manifest.plugin.id.clone(),

            plugin_version: manifest.plugin.version.clone(),

            permissions: PermissionGrant::default(),

            capabilities: HashSet::new(),
        }
    }

    pub fn validate(&self, manifest: &PluginManifest) -> RuntimeResult<()> {
        if self.plugin_id != manifest.plugin.id || self.plugin_version != manifest.plugin.version {
            return Err(RuntimeError::InvalidApproval);
        }

        if self.permissions.network && !manifest.permissions.network {
            return Err(RuntimeError::InvalidApproval);
        }

        if self.permissions.persistent_storage && !manifest.permissions.persistent_storage {
            return Err(RuntimeError::InvalidApproval);
        }

        for capability in &self.capabilities {
            if !manifest.capabilities.provides.contains(capability) {
                return Err(RuntimeError::InvalidApproval);
            }
        }

        Ok(())
    }
}
