use std::time::Duration;

use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    pub expected_plugin_id: String,

    pub instance_id: Uuid,

    pub host_version: String,

    pub data_directory: String,

    pub handshake_timeout: Duration,

    pub channel_capacity: usize,

    pub command_timeout: Duration,

    pub max_pending_commands: usize,
}

impl ConnectionConfig {
    pub fn new(plugin_id: impl Into<String>, data_directory: impl Into<String>) -> Self {
        Self {
            expected_plugin_id: plugin_id.into(),

            instance_id: Uuid::new_v4(),

            host_version: env!("CARGO_PKG_VERSION").into(),

            data_directory: data_directory.into(),

            handshake_timeout: Duration::from_secs(10),

            channel_capacity: 32,

            command_timeout: Duration::from_secs(30),

            max_pending_commands: 32,
        }
    }
}
