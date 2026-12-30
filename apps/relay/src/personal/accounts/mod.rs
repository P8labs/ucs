mod error;
mod manager;
mod mapping;
mod operations;
mod validation;

#[cfg(test)]
mod tests;

pub use manager::AccountManager;

pub(super) use operations::add_account;
