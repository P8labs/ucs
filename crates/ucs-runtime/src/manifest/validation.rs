use std::{
    collections::HashSet,
    path::{Component, Path},
};

use ucs_plugin_protocol::{SUPPORTED_API_VERSIONS, negotiate_api_version};

use crate::{RuntimeError, RuntimeResult};

use super::{MANIFEST_VERSION, PluginManifest};

fn invalid(message: impl Into<String>) -> RuntimeError {
    RuntimeError::InvalidManifest(message.into())
}

pub fn is_valid_plugin_id(id: &str) -> bool {
    if id.len() > 128 {
        return false;
    }

    let segments: Vec<_> = id.split('.').collect();

    if segments.len() < 2 {
        return false;
    }

    segments.iter().all(|segment| {
        let bytes = segment.as_bytes();

        !bytes.is_empty()
            && bytes.len() <= 63
            && bytes[0].is_ascii_lowercase()
            && bytes[bytes.len() - 1] != b'-'
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
    })
}

pub fn is_valid_entrypoint(entrypoint: &str) -> bool {
    if entrypoint.is_empty()
        || entrypoint.len() > 256
        || entrypoint.contains('\\')
        || entrypoint.contains('\0')
    {
        return false;
    }

    if entrypoint
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return false;
    }

    let path = Path::new(entrypoint);

    !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

pub fn validate_manifest(manifest: &PluginManifest) -> RuntimeResult<()> {
    if manifest.manifest_version != MANIFEST_VERSION {
        return Err(invalid("Unsupported manifest version"));
    }

    let plugin = &manifest.plugin;

    if !is_valid_plugin_id(&plugin.id) {
        return Err(invalid("Invalid plugin ID"));
    }

    if plugin.name.trim().is_empty() || plugin.name.len() > 128 {
        return Err(invalid("Invalid plugin name"));
    }

    if semver::Version::parse(&plugin.version).is_err() {
        return Err(invalid("Invalid semantic version"));
    }

    if plugin.api_versions.contains(&0)
        || negotiate_api_version(SUPPORTED_API_VERSIONS, &plugin.api_versions).is_none()
    {
        return Err(invalid("No compatible API version"));
    }

    if !is_valid_entrypoint(&manifest.runtime.entrypoint) {
        return Err(RuntimeError::InvalidEntrypoint);
    }

    let mut capabilities = HashSet::new();

    for capability in &manifest.capabilities.provides {
        if !capabilities.insert(*capability) {
            return Err(invalid("Duplicate capability"));
        }
    }

    if manifest.permissions.host_filesystem {
        return Err(invalid(
            "Unrestricted host filesystem access \
             is not supported",
        ));
    }

    validate_resources(manifest)?;

    validate_restart(manifest)?;

    Ok(())
}

fn validate_resources(manifest: &PluginManifest) -> RuntimeResult<()> {
    let resources = &manifest.resources;

    if !(16..=4096).contains(&resources.memory_mb) {
        return Err(invalid(
            "Memory limit must be between \
             16 and 4096 MB",
        ));
    }

    if !(1..=800).contains(&resources.cpu_percent) {
        return Err(invalid(
            "CPU limit must be between \
             1 and 800 percent",
        ));
    }

    if !(1..=256).contains(&resources.max_processes) {
        return Err(invalid(
            "Process limit must be between \
             1 and 256",
        ));
    }

    Ok(())
}

fn validate_restart(manifest: &PluginManifest) -> RuntimeResult<()> {
    let restart = &manifest.restart;

    if restart.max_attempts > 100 {
        return Err(invalid("Too many restart attempts"));
    }

    if !(100..=300_000).contains(&restart.backoff_ms) {
        return Err(invalid(
            "Restart backoff must be between \
             100 and 300000 milliseconds",
        ));
    }

    Ok(())
}
