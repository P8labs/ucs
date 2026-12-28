use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::{RuntimeError, RuntimeResult};

use super::{PluginManifest, validate_manifest};

pub const MAX_MANIFEST_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct LoadedPlugin {
    pub manifest: PluginManifest,

    pub directory: PathBuf,

    pub entrypoint: PathBuf,
}

pub fn parse_manifest(content: &str) -> RuntimeResult<PluginManifest> {
    if content.len() > MAX_MANIFEST_SIZE {
        return Err(RuntimeError::InvalidManifest(
            "Manifest exceeds size limit".into(),
        ));
    }

    let manifest: PluginManifest = toml::from_str(content)?;

    validate_manifest(&manifest)?;

    Ok(manifest)
}

pub fn load_plugin(directory: impl AsRef<Path>) -> RuntimeResult<LoadedPlugin> {
    let directory = fs::canonicalize(directory)?;

    if !directory.is_dir() {
        return Err(RuntimeError::InvalidManifest(
            "Plugin directory is invalid".into(),
        ));
    }

    let manifest_path = directory.join("plugin.toml");

    let metadata = fs::symlink_metadata(&manifest_path)?;

    if !metadata.is_file() {
        return Err(RuntimeError::InvalidManifest(
            "Manifest must be a regular file".into(),
        ));
    }

    let file = fs::File::open(manifest_path)?;

    let mut content = String::new();

    file.take((MAX_MANIFEST_SIZE + 1) as u64)
        .read_to_string(&mut content)?;

    let manifest = parse_manifest(&content)?;

    let entrypoint = resolve_entrypoint(&directory, &manifest.runtime.entrypoint)?;

    Ok(LoadedPlugin {
        manifest,
        directory,
        entrypoint,
    })
}

fn resolve_entrypoint(directory: &Path, entrypoint: &str) -> RuntimeResult<PathBuf> {
    let path = directory.join(entrypoint);

    let resolved = fs::canonicalize(path).map_err(|_| RuntimeError::InvalidEntrypoint)?;

    if !resolved.starts_with(directory) {
        return Err(RuntimeError::InvalidEntrypoint);
    }

    let metadata = fs::metadata(&resolved)?;

    if !metadata.is_file() {
        return Err(RuntimeError::InvalidEntrypoint);
    }

    #[cfg(unix)]
    {
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(RuntimeError::InvalidEntrypoint);
        }
    }

    Ok(resolved)
}
