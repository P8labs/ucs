use std::path::PathBuf;

use crate::{manifest::ResourceConfig, security::PermissionGrant};

#[derive(Debug, Clone)]
pub struct SandboxConfig {
    pub package_directory: PathBuf,
    pub entrypoint: PathBuf,
    pub data_directory: PathBuf,
    pub socket_path: PathBuf,
    pub permissions: PermissionGrant,
    pub resources: ResourceConfig,
}
