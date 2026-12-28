use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};

use directories::ProjectDirs;
use zeroize::Zeroizing;

use crate::{CryptoError, CryptoResult, Identity};

pub struct IdentityStore {
    root: PathBuf,
}

impl IdentityStore {
    pub fn new() -> CryptoResult<Self> {
        let dirs =
            ProjectDirs::from("in", "P8labs", "ucs").ok_or(CryptoError::StorageUnavailable)?;

        let root = dirs.data_local_dir().join("identities");

        fs::create_dir_all(&root)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
        }

        Ok(Self { root })
    }

    fn path(&self, address: &str) -> CryptoResult<PathBuf> {
        if address.is_empty()
            || address.len() > 253
            || !address.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
        {
            return Err(CryptoError::InvalidAddress);
        }

        Ok(self.root.join(format!("{address}.key")))
    }

    pub fn load(&self, address: &str) -> CryptoResult<Identity> {
        let path = self.path(address)?;

        let bytes = Zeroizing::new(fs::read(path)?);

        let key: &[u8; 32] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::InvalidIdentity)?;

        Ok(Identity::from_bytes(key))
    }

    pub fn create(&self, address: &str) -> CryptoResult<Identity> {
        let path = self.path(address)?;
        let identity = Identity::generate();

        let bytes = Zeroizing::new(identity.private_key_bytes());

        let mut options = OpenOptions::new();

        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(path)?;

        file.write_all(&bytes[..])?;
        file.sync_all()?;

        Ok(identity)
    }

    pub fn load_or_create(&self, address: &str) -> CryptoResult<Identity> {
        match self.load(address) {
            Ok(identity) => Ok(identity),

            Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                self.create(address)
            }

            Err(error) => Err(error),
        }
    }
}
