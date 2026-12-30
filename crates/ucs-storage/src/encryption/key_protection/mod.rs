mod error;
mod format;
mod kdf;

#[cfg(test)]
mod tests;

pub use error::{KeyProtectionError, KeyProtectionResult};

pub use format::{ENCRYPTED_KEY_SIZE, KEY_FORMAT_VERSION, protect_key, unlock_key};

pub use kdf::{MAX_UNLOCK_SECRET_SIZE, MIN_UNLOCK_SECRET_SIZE};
