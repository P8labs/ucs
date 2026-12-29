use std::{env, path::PathBuf};

use anyhow::{Context, Result, ensure};

use uuid::Uuid;

use zeroize::Zeroizing;

use ucs_runtime::security::{InstanceAuth, InstanceToken};

pub const PLUGIN_ID: &str = "org.ucs.echo";

pub struct Config {
    pub plugin_id: String,
    pub instance_id: Uuid,
    pub socket_path: PathBuf,
    pub data_directory: PathBuf,
    pub host_version: String,
    pub auth: InstanceAuth,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let plugin_id = required("UCS_PLUGIN_ID")?;

        ensure!(plugin_id == PLUGIN_ID, "Unexpected plugin identity");

        let instance_id =
            Uuid::parse_str(&required("UCS_INSTANCE_ID")?).context("Invalid instance ID")?;

        let token_hex = Zeroizing::new(required("UCS_INSTANCE_TOKEN")?);

        let token =
            InstanceToken::from_hex(token_hex.as_str()).context("Invalid instance token")?;

        let socket_path = PathBuf::from(required("UCS_SOCKET_PATH")?);

        let data_directory = PathBuf::from(required("UCS_DATA_DIR")?);

        let host_version = required("UCS_HOST_VERSION")?;

        ensure!(socket_path.is_absolute(), "Socket path must be absolute");

        ensure!(
            data_directory.is_absolute(),
            "Data directory must be absolute"
        );

        Ok(Self {
            plugin_id,
            instance_id,
            socket_path,
            data_directory,
            host_version,

            auth: InstanceAuth::new(instance_id, token),
        })
    }
}

fn required(key: &str) -> Result<String> {
    env::var(key).with_context(|| format!("Missing environment variable: {key}"))
}
