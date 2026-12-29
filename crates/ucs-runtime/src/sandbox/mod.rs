mod backend;
mod config;
mod resources;

pub mod paths;

#[cfg(target_os = "linux")]
mod bubblewrap;

#[cfg(target_os = "linux")]
mod validation;

#[cfg(target_os = "linux")]
mod scope;

pub use backend::SandboxBackend;
pub use config::SandboxConfig;
pub use resources::ResourceLimits;

#[cfg(target_os = "linux")]
pub use bubblewrap::Bubblewrap;

#[cfg(target_os = "linux")]
pub use validation::{sandbox_entrypoint, validate_config};

#[cfg(target_os = "linux")]
pub use scope::ResourceScope;
