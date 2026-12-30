use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{ErrorKind, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

use anyhow::{Context, Result, ensure};

use serde::Deserialize;

use ucs_models::Capability;

use ucs_runtime::{manifest::LoadedPlugin, security::PluginApproval};

const MAX_APPROVAL_FILE_SIZE: u64 = 64 * 1024;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ApprovalStore {
    #[serde(default)]
    plugins: HashMap<String, ApprovalEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApprovalEntry {
    version: String,

    #[serde(default)]
    enabled: bool,

    #[serde(default)]
    network: bool,

    #[serde(default)]
    persistent_storage: bool,

    #[serde(default)]
    capabilities: HashSet<Capability>,
}

impl ApprovalStore {
    pub(super) fn load(path: &Path) -> Result<Self> {
        let file = match File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
        {
            Ok(file) => file,

            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(Self::default());
            }

            Err(error) => return Err(error.into()),
        };

        let metadata = file.metadata()?;

        ensure!(
            metadata.is_file(),
            "Plugin approvals must be a regular file"
        );

        ensure!(
            metadata.uid() == rustix::process::geteuid().as_raw(),
            "Invalid plugin approval file owner"
        );

        ensure!(
            metadata.mode() & 0o777 == 0o600,
            "Plugin approval file must have mode 0600"
        );

        ensure!(
            metadata.nlink() == 1,
            "Plugin approval file must not be hard-linked"
        );

        ensure!(
            metadata.len() <= MAX_APPROVAL_FILE_SIZE,
            "Plugin approval file is too large"
        );

        let mut contents = String::new();

        file.take(MAX_APPROVAL_FILE_SIZE + 1)
            .read_to_string(&mut contents)?;

        ensure!(
            contents.len() as u64 <= MAX_APPROVAL_FILE_SIZE,
            "Plugin approval file is too large"
        );

        toml::from_str(&contents).context("Invalid plugin approval configuration")
    }

    pub(super) fn approval_for(&self, plugin: &LoadedPlugin) -> Result<Option<PluginApproval>> {
        let metadata = &plugin.manifest.plugin;

        let Some(entry) = self.plugins.get(&metadata.id) else {
            return Ok(None);
        };

        if !entry.enabled {
            return Ok(None);
        }

        if entry.version != metadata.version {
            tracing::warn!(
                plugin_id = %metadata.id,
                "Plugin version requires new approval"
            );

            return Ok(None);
        }

        let mut approval = PluginApproval::denied(&plugin.manifest);

        approval.permissions.network = entry.network;

        approval.permissions.persistent_storage = entry.persistent_storage;

        approval.capabilities = entry.capabilities.clone();

        approval.validate(&plugin.manifest)?;

        Ok(Some(approval))
    }
}
