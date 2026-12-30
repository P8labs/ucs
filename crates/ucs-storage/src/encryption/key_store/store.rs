use std::{os::fd::OwnedFd, path::Path};

use crate::encryption::{
    StorageKey,
    key_protection::{protect_key, unlock_key},
};

use super::{
    directory::open_directory,
    error::KeyStoreResult,
    file::{read_key, write_key},
};

#[derive(Debug)]
pub struct StorageKeyStore {
    directory: OwnedFd,
}

impl StorageKeyStore {
    pub fn open(directory: impl AsRef<Path>) -> KeyStoreResult<Self> {
        let directory = open_directory(directory.as_ref())?;

        Ok(Self { directory })
    }

    pub fn create(&self, secret: &[u8]) -> KeyStoreResult<StorageKey> {
        let key = StorageKey::generate()?;

        let record = protect_key(&key, secret)?;

        write_key(&self.directory, &record)?;

        Ok(key)
    }

    pub fn load(&self, secret: &[u8]) -> KeyStoreResult<StorageKey> {
        let record = read_key(&self.directory)?;

        let key = unlock_key(&record, secret)?;

        Ok(key)
    }
}
