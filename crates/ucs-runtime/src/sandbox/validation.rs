use std::{
    fs,
    os::unix::fs::FileTypeExt,
    path::{Path, PathBuf},
};

use crate::{RuntimeError, RuntimeResult};

use super::{SandboxConfig, paths::PLUGIN_DIRECTORY};

pub fn validate_config(config: &SandboxConfig) -> RuntimeResult<()> {
    if !config.package_directory.is_absolute()
        || !config.data_directory.is_absolute()
        || !config.socket_path.is_absolute()
        || !config.entrypoint.is_absolute()
    {
        return Err(RuntimeError::InvalidSandboxConfig);
    }

    if !config.package_directory.is_dir()
        || !config.data_directory.is_dir()
        || !config.entrypoint.is_file()
    {
        return Err(RuntimeError::InvalidSandboxConfig);
    }

    let socket = fs::symlink_metadata(&config.socket_path)?;

    if !socket.file_type().is_socket() {
        return Err(RuntimeError::InvalidSandboxConfig);
    }

    let package = fs::canonicalize(&config.package_directory)?;

    let entrypoint = fs::canonicalize(&config.entrypoint)?;

    let data = fs::canonicalize(&config.data_directory)?;

    if !entrypoint.starts_with(&package) {
        return Err(RuntimeError::InvalidSandboxConfig);
    }

    if package == Path::new("/")
        || data == Path::new("/")
        || package.starts_with(&data)
        || data.starts_with(&package)
    {
        return Err(RuntimeError::InvalidSandboxConfig);
    }

    Ok(())
}

pub fn sandbox_entrypoint(config: &SandboxConfig) -> RuntimeResult<PathBuf> {
    let package = fs::canonicalize(&config.package_directory)?;

    let entrypoint = fs::canonicalize(&config.entrypoint)?;

    let relative = entrypoint
        .strip_prefix(&package)
        .map_err(|_| RuntimeError::InvalidSandboxConfig)?;

    if relative.as_os_str().is_empty() {
        return Err(RuntimeError::InvalidSandboxConfig);
    }

    Ok(Path::new(PLUGIN_DIRECTORY).join(relative))
}
