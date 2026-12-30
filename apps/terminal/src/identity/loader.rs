use anyhow::{Context, Result};

use ucs_crypto::{Identity, IdentityStore};

use super::passphrase::{new_passphrase, unlock_passphrase};

pub fn load_identity(address: &str) -> Result<Identity> {
    let store = IdentityStore::new().context("Unable to initialize identity store")?;

    if store.exists(address)? {
        unlock_identity(&store, address)
    } else {
        create_identity(&store, address)
    }
}

fn unlock_identity(store: &IdentityStore, address: &str) -> Result<Identity> {
    eprintln!("[identity] Unlock identity.");

    let passphrase = unlock_passphrase()?;

    let identity = store.load(address, passphrase.as_bytes())?;

    drop(passphrase);

    eprintln!("[identity] Identity unlocked.");

    Ok(identity)
}

fn create_identity(store: &IdentityStore, address: &str) -> Result<Identity> {
    eprintln!("[identity] Create identity.");

    let passphrase = new_passphrase()?;

    let identity = store.load_or_create(address, passphrase.as_bytes())?;

    drop(passphrase);

    eprintln!("[identity] Identity initialized.");

    Ok(identity)
}
