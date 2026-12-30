use std::{env, path::PathBuf};

use anyhow::{Context, Result};

use directories::ProjectDirs;

#[derive(Debug, Clone)]
pub struct PluginConfig {
    pub package_directory: PathBuf,
    pub data_directory: PathBuf,
}

impl PluginConfig {
    pub fn from_env() -> Result<Option<Self>> {
        let Some(package_directory) = env::var_os("UCS_ECHO_PLUGIN") else {
            return Ok(None);
        };

        let package_directory = PathBuf::from(package_directory)
            .canonicalize()
            .context("Invalid Echo package directory")?;

        let data_directory = match env::var_os("UCS_PLUGIN_DATA_DIR") {
            Some(path) => PathBuf::from(path),

            None => {
                let dirs = ProjectDirs::from("in", "P8labs", "ucs")
                    .context("Unable to resolve UCS data directory")?;

                dirs.data_local_dir().join("plugins")
            }
        };

        Ok(Some(Self {
            package_directory,
            data_directory,
        }))
    }
}
