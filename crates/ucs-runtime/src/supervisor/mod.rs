mod backoff;
mod config;
mod state;
mod status;

#[cfg(unix)]
mod process;

#[cfg(unix)]
mod registry;

#[cfg(unix)]
mod worker;

pub use backoff::{MAX_BACKOFF_MS, STABLE_UPTIME, restart_delay, should_restart};

pub use config::SupervisorConfig;

pub use state::ProcessState;

pub use status::PluginStatus;

#[cfg(unix)]
pub use process::PluginProcess;

#[cfg(unix)]
pub use registry::PluginSupervisor;
