mod config;
mod state;

#[cfg(unix)]
mod process;

pub use config::SupervisorConfig;
pub use state::ProcessState;

#[cfg(unix)]
pub use process::PluginProcess;
