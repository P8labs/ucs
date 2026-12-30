mod model;
mod repository;

#[cfg(test)]
mod tests;

pub use model::{DesiredState, StoredAccount};

pub use repository::{AccountRepository, AccountRepositoryError, RepositoryResult};
