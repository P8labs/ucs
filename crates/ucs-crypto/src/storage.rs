use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use zeroize::Zeroizing;

use crate::{
    CryptoError, CryptoResult, Identity,
    encryption::{ENCRYPTED_IDENTITY_SIZE, decrypt_identity, encrypt_identity},
};

#[cfg(target_os = "linux")]
mod atomic;

#[cfg(target_os = "linux")]
mod secure;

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
    fn read_identity(
        &self,
        address: &str,
    ) -> CryptoResult<Zeroizing<[u8; ENCRYPTED_IDENTITY_SIZE]>> {
        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        let mut file = secure::open_identity(&directory, &filename)?;

        if file.metadata()?.len() != ENCRYPTED_IDENTITY_SIZE as u64 {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        let mut bytes = Zeroizing::new([0u8; ENCRYPTED_IDENTITY_SIZE]);

        file.read_exact(&mut bytes[..])?;

        let mut extra = Zeroizing::new([0u8; 1]);

        if file.read(&mut extra[..])? != 0 {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        secure::validate_identity_file(&file)?;

        if file.metadata()?.len() != ENCRYPTED_IDENTITY_SIZE as u64 {
            return Err(CryptoError::InvalidEncryptedIdentity);
        }

        Ok(bytes)
    }

    #[cfg(target_os = "linux")]
    pub fn load(&self, address: &str, passphrase: &[u8]) -> CryptoResult<Identity> {
        let bytes = self.read_identity(address)?;

        decrypt_identity(&bytes[..], address, passphrase)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn load(&self, _address: &str, _passphrase: &[u8]) -> CryptoResult<Identity> {
        Err(CryptoError::UnsupportedPlatform)
    }

    #[cfg(target_os = "linux")]
    pub fn create(&self, address: &str, passphrase: &[u8]) -> CryptoResult<Identity> {
        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        let identity = Identity::generate();

        let encrypted = encrypt_identity(&identity, address, passphrase)?;

        atomic::write_identity(&directory, &filename, &encrypted)?;

        Ok(identity)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn create(&self, _address: &str, _passphrase: &[u8]) -> CryptoResult<Identity> {
        Err(CryptoError::UnsupportedPlatform)
    }

    pub fn load_or_create(&self, address: &str, passphrase: &[u8]) -> CryptoResult<Identity> {
        match self.load(address, passphrase) {
            Ok(identity) => Ok(identity),

            Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                match self.create(address, passphrase) {
                    Ok(identity) => Ok(identity),

                    Err(CryptoError::IdentityAlreadyExists) => self.load(address, passphrase),

                    Err(error) => Err(error),
                }
            }

            Err(error) => Err(error),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn exists(&self, address: &str) -> CryptoResult<bool> {
        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        match secure::open_identity(&directory, &filename) {
            Ok(_) => Ok(true),

            Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(false),

            Err(error) => Err(error),
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn exists(&self, _address: &str) -> CryptoResult<bool> {
        Err(CryptoError::UnsupportedPlatform)
    }
}

#[cfg(target_os = "linux")]
fn initialize_directory(root: &Path) -> CryptoResult<()> {
    use std::os::unix::fs::DirBuilderExt;

    if let Some(parent) = root.parent() {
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
    if address.is_empty() || address.len() > 253 {
        return false;
    }

    address.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}
