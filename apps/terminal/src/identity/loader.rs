use std::io;

use anyhow::{Context, Result};

use ucs_crypto::{CryptoError, Identity, IdentityFormat, IdentityStore};

use super::passphrase::{new_passphrase, unlock_passphrase};

pub fn load_identity(address: &str) -> Result<Identity> {
    let store = IdentityStore::new().context("Unable to initialize identity store")?;

    match store.format(address) {
        Ok(IdentityFormat::Legacy) => load_legacy(&store, address),

        Ok(IdentityFormat::EncryptedV1) => unlock_encrypted(&store, address),

        Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            create_encrypted(&store, address)
        }

        Err(error) => Err(error.into()),
    }
}

fn load_legacy(store: &IdentityStore, address: &str) -> Result<Identity> {
    eprintln!(
        "[identity] Warning: identity is stored \
         without encryption."
    );

    let identity = store.load(address)?;

    Ok(identity)
}

fn unlock_encrypted(store: &IdentityStore, address: &str) -> Result<Identity> {
    eprintln!("[identity] Encrypted identity found.");

    let passphrase = unlock_passphrase()?;

    let identity = store.load_encrypted(address, passphrase.as_bytes())?;

    drop(passphrase);

    eprintln!("[identity] Identity unlocked.");

    Ok(identity)
}

fn create_encrypted(store: &IdentityStore, address: &str) -> Result<Identity> {
    eprintln!("[identity] No existing identity found.");

    eprintln!("[identity] Creating encrypted identity.");

    let passphrase = new_passphrase()?;

    let identity = store.load_or_create_encrypted(address, passphrase.as_bytes())?;

    drop(passphrase);

    eprintln!("[identity] Encrypted identity initialized.");

    Ok(identity)
}
