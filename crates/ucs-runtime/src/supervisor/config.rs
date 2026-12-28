use std::{path::PathBuf, time::Duration};

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub runtime_directory: PathBuf,

    pub data_directory: PathBuf,

    pub startup_timeout: Duration,

    pub shutdown_timeout: Duration,

    pub server_shutdown_timeout: Duration,
}

impl SupervisorConfig {
    pub fn new(runtime_directory: impl Into<PathBuf>, data_directory: impl Into<PathBuf>) -> Self {
        Self {
            runtime_directory: runtime_directory.into(),

            data_directory: data_directory.into(),

            startup_timeout: Duration::from_secs(15),

            shutdown_timeout: Duration::from_secs(5),

            server_shutdown_timeout: Duration::from_secs(5),
        }
    }
}
