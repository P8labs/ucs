use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use zeroize::Zeroizing;

use crate::{CryptoError, CryptoResult, Identity, identity::PRIVATE_KEY_SIZE};

#[cfg(target_os = "linux")]
mod secure;

#[cfg(target_os = "linux")]
mod atomic;

#[derive(Debug, Clone)]
pub struct IdentityStore {
    root: PathBuf,
}

impl IdentityStore {
    pub fn new() -> CryptoResult<Self> {
        let directories =
            ProjectDirs::from("in", "P8labs", "ucs").ok_or(CryptoError::StorageUnavailable)?;

        let root = directories.data_local_dir().join("identities");

        Self::with_root(root)
    }

    pub fn with_root(root: impl Into<PathBuf>) -> CryptoResult<Self> {
        let root = root.into();

        initialize_directory(&root)?;

        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn filename(address: &str) -> CryptoResult<String> {
        if !valid_address(address) {
            return Err(CryptoError::InvalidAddress);
        }

        Ok(format!("{address}.key"))
    }

    #[cfg(target_os = "linux")]
    pub fn load(&self, address: &str) -> CryptoResult<Identity> {
        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        let mut file = secure::open_identity(&directory, &filename)?;

        if file.metadata()?.len() != PRIVATE_KEY_SIZE as u64 {
            return Err(CryptoError::InvalidIdentity);
        }

        let mut bytes = Zeroizing::new([0u8; PRIVATE_KEY_SIZE]);

        file.read_exact(&mut bytes[..])?;

        let mut extra = Zeroizing::new([0u8; 1]);

        if file.read(&mut extra[..])? != 0 {
            return Err(CryptoError::InvalidIdentity);
        }

        secure::validate_identity_file(&file)?;

        Ok(Identity::from_bytes(&bytes))
    }

    #[cfg(target_os = "linux")]
    pub fn create(&self, address: &str) -> CryptoResult<Identity> {
        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        let identity = Identity::generate();

        let bytes = Zeroizing::new(identity.private_key_bytes());

        atomic::write_identity(&directory, &filename, &bytes[..])?;

        Ok(identity)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn load(&self, _address: &str) -> CryptoResult<Identity> {
        Err(CryptoError::UnsupportedPlatform)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn create(&self, _address: &str) -> CryptoResult<Identity> {
        Err(CryptoError::UnsupportedPlatform)
    }

    pub fn load_or_create(&self, address: &str) -> CryptoResult<Identity> {
        match self.load(address) {
            Ok(identity) => Ok(identity),

            Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                match self.create(address) {
                    Ok(identity) => Ok(identity),

                    Err(CryptoError::IdentityAlreadyExists) => self.load(address),

                    Err(error) => Err(error),
                }
            }

            Err(error) => Err(error),
        }
    }
}

#[cfg(target_os = "linux")]
fn initialize_directory(root: &Path) -> CryptoResult<()> {
    use std::os::unix::fs::DirBuilderExt;

    if let Some(parent) = root.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let result = fs::DirBuilder::new().mode(0o700).create(root);

    match result {
        Ok(()) => {}

        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}

        Err(error) => return Err(error.into()),
    }

    secure::open_directory(root)?;

    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn initialize_directory(_root: &Path) -> CryptoResult<()> {
    Err(CryptoError::UnsupportedPlatform)
}

pub(crate) fn valid_address(address: &str) -> bool {
    !address.is_empty()
        && address.len() <= 253
        && address.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}
