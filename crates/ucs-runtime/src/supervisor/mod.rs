mod backoff;
mod config;
mod state;
mod status;

#[cfg(target_os = "linux")]
mod process;

#[cfg(target_os = "linux")]
mod registry;

#[cfg(target_os = "linux")]
mod worker;

pub use backoff::{MAX_BACKOFF_MS, STABLE_UPTIME, restart_delay, should_restart};

pub use config::SupervisorConfig;
pub use state::ProcessState;
pub use status::PluginStatus;

#[cfg(target_os = "linux")]
pub use process::PluginProcess;

#[cfg(target_os = "linux")]
pub use registry::PluginSupervisor;
