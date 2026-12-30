use anyhow::{Context, Result, ensure};

use zeroize::Zeroizing;

use ucs_crypto::encryption::MAX_PASSPHRASE_SIZE;

const MIN_PASSPHRASE_SIZE: usize = 12;

fn read_passphrase(prompt: &str) -> Result<Zeroizing<String>> {
    let passphrase = Zeroizing::new(
        rpassword::prompt_password(prompt).context("Unable to read passphrase from terminal")?,
    );

    ensure!(!passphrase.is_empty(), "Passphrase must not be empty");

    ensure!(
        passphrase.len() <= MAX_PASSPHRASE_SIZE,
        "Passphrase exceeds maximum supported size"
    );

    Ok(passphrase)
}

pub(super) fn unlock_passphrase() -> Result<Zeroizing<String>> {
    read_passphrase("Enter passphrase: ")
}

pub(super) fn new_passphrase() -> Result<Zeroizing<String>> {
    let passphrase = read_passphrase("Enter new passphrase: ")?;

    ensure!(
        passphrase.len() >= MIN_PASSPHRASE_SIZE,
        "Passphrase must contain at least \
         {MIN_PASSPHRASE_SIZE} bytes"
    );

    let confirmation = read_passphrase("Confirm passphrase: ")?;

    ensure!(
        passphrase.as_bytes() == confirmation.as_bytes(),
        "Passphrases do not match"
    );

    Ok(passphrase)
}
