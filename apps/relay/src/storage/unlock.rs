use std::{env, fs::File, io::Read, path::Path};

use anyhow::{Context, Result, bail, ensure};

use zeroize::Zeroizing;

use ucs_storage::encryption::{
    StorageCipher,
    key_protection::{MAX_UNLOCK_SECRET_SIZE, MIN_UNLOCK_SECRET_SIZE},
    key_store::StorageKeyStore,
};

use crate::storage::path;

const CREDENTIAL_NAME: &str = "ucs-storage-unlock";

fn unlock_secret(initialize: bool) -> Result<Zeroizing<Vec<u8>>> {
    if let Some(directory) = env::var_os("CREDENTIALS_DIRECTORY") {
        let path = std::path::PathBuf::from(directory).join(CREDENTIAL_NAME);

        let file = File::open(path).context("Cannot open storage credential")?;

        let mut secret = Zeroizing::new(Vec::new());

        file.take((MAX_UNLOCK_SECRET_SIZE + 1) as u64)
            .read_to_end(&mut secret)?;

        validate_secret(&secret)?;

        return Ok(secret);
    }

    let password = Zeroizing::new(rpassword::prompt_password("Storage passphrase: ")?);

    validate_secret(password.as_bytes())?;

    if initialize {
        let confirmation = Zeroizing::new(rpassword::prompt_password("Confirm passphrase: ")?);

        ensure!(
            password.as_bytes() == confirmation.as_bytes(),
            "Passphrases do not match"
        );
    }

    Ok(Zeroizing::new(password.as_bytes().to_vec()))
}

fn validate_secret(secret: &[u8]) -> Result<()> {
    ensure!(
        (MIN_UNLOCK_SECRET_SIZE..=MAX_UNLOCK_SECRET_SIZE).contains(&secret.len()),
        "Invalid storage unlock secret length"
    );

    Ok(())
}
pub async fn initialize(directory: &Path) -> Result<()> {
    let directory = directory.to_path_buf();

    tokio::task::spawn_blocking(move || {
        path::initialize_directory(&directory)?;

        let filenames = [path::DATABASE_FILENAME, "storage.key"]
            .into_iter()
            .chain(path::DATABASE_SIDECARS.iter().copied());

        for name in filenames {
            match directory.join(name).symlink_metadata() {
                Ok(_) => {
                    bail!("Storage already exists: {name}");
                }

                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}

                Err(error) => return Err(error.into()),
            }
        }

        let store = StorageKeyStore::open(&directory)?;

        let secret = unlock_secret(true)?;

        let _key = store.create(&secret)?;

        tracing::info!("Encrypted storage initialized");

        Ok(())
    })
    .await?
}

pub async fn unlock(directory: &Path) -> Result<StorageCipher> {
    let directory = directory.to_path_buf();

    tokio::task::spawn_blocking(move || {
        let store = StorageKeyStore::open(&directory)?;

        let secret = unlock_secret(false)?;

        let key = store.load(&secret).context("Cannot unlock relay storage")?;

        Ok(StorageCipher::new(key))
    })
    .await?
}
