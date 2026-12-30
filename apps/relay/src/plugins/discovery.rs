use std::{collections::HashSet, fs, io::ErrorKind, path::Path};

use anyhow::{Context, Result, ensure};

use ucs_runtime::manifest::{LoadedPlugin, load_plugin};

const MAX_PACKAGES: usize = 128;

pub(super) fn discover(directory: &Path) -> Result<Vec<LoadedPlugin>> {
    let metadata = match fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,

        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(Vec::new());
        }

        Err(error) => return Err(error.into()),
    };

    ensure!(
        metadata.is_dir() && !metadata.file_type().is_symlink(),
        "Invalid plugin packages directory"
    );

    let directory = directory.canonicalize()?;

    let mut plugins = Vec::new();
    let mut identifiers = HashSet::new();

    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;

        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }

        let path = entry.path();

        if !path.join("plugin.toml").is_file() {
            continue;
        }

        ensure!(
            plugins.len() < MAX_PACKAGES,
            "Plugin package capacity exceeded"
        );

        let plugin = load_plugin(&path)
            .with_context(|| format!("Invalid plugin package: {}", path.display(),))?;

        let plugin_id = &plugin.manifest.plugin.id;

        ensure!(
            entry.file_name().to_str() == Some(plugin_id.as_str()),
            "Package directory must match plugin identifier"
        );

        ensure!(
            identifiers.insert(plugin_id.clone()),
            "Duplicate plugin identifier: {plugin_id}"
        );

        plugins.push(plugin);
    }

    plugins.sort_by(|a, b| a.manifest.plugin.id.cmp(&b.manifest.plugin.id));

    Ok(plugins)
}
