use std::{env, path::PathBuf};

use anyhow::{Context, Result, ensure};

use directories::ProjectDirs;

#[derive(Debug, Clone)]
pub struct PluginConfig {
    pub packages_directory: PathBuf,
    pub data_directory: PathBuf,
    pub approvals_file: PathBuf,
}

impl PluginConfig {
    pub fn from_env() -> Result<Self> {
        let dirs = ProjectDirs::from("in", "P8labs", "ucs")
            .context("Unable to resolve UCS directories")?;

        let packages_directory = env::var_os("UCS_PLUGIN_PACKAGES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs.data_local_dir().join("packages"));

        let data_directory = env::var_os("UCS_PLUGIN_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs.data_local_dir().join("plugins"));

        let approvals_file = env::var_os("UCS_PLUGIN_APPROVALS_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs.config_dir().join("plugins.toml"));

        for path in [&packages_directory, &data_directory, &approvals_file] {
            ensure!(
                path.is_absolute(),
                "Plugin configuration paths must be absolute"
            );
        }

        ensure!(
            !packages_directory.starts_with(&data_directory)
                && !data_directory.starts_with(&packages_directory),
            "Plugin package and data directories must be separate"
        );

        Ok(Self {
            packages_directory,
            data_directory,
            approvals_file,
        })
    }
}
