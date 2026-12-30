mod error;
mod guard;
mod lifecycle;
mod manager;
mod mapping;
mod operations;
mod validation;

#[cfg(target_os = "linux")]
pub(super) mod recovery;

#[cfg(test)]
mod tests;

pub use manager::AccountManager;

pub(super) use operations::add_account;

pub(super) use lifecycle::{LifecycleOperation, execute as execute_lifecycle};
