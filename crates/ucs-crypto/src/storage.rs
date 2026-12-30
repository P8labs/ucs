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

mod format;

pub use format::IdentityFormat;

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
        let bytes = self.read_identity(address)?;

        match format::detect_format(&bytes[..])? {
            IdentityFormat::Legacy => {
                let mut seed = Zeroizing::new([0u8; PRIVATE_KEY_SIZE]);

                seed.copy_from_slice(&bytes[..]);

                Ok(Identity::from_bytes(&seed))
            }

            IdentityFormat::EncryptedV1 => Err(CryptoError::PassphraseRequired),
        }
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

    #[cfg(target_os = "linux")]
    pub fn load_encrypted(&self, address: &str, passphrase: &[u8]) -> CryptoResult<Identity> {
        use crate::encryption::decrypt_identity;

        let bytes = self.read_identity(address)?;

        match format::detect_format(&bytes[..])? {
            IdentityFormat::Legacy => Err(CryptoError::LegacyIdentity),

            IdentityFormat::EncryptedV1 => decrypt_identity(&bytes[..], address, passphrase),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn create_encrypted(&self, address: &str, passphrase: &[u8]) -> CryptoResult<Identity> {
        use crate::encryption::encrypt_identity;

        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        let identity = Identity::generate();

        let encrypted = encrypt_identity(&identity, address, passphrase)?;

        atomic::write_identity(&directory, &filename, &encrypted)?;

        Ok(identity)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn create_encrypted(&self, _address: &str, _passphrase: &[u8]) -> CryptoResult<Identity> {
        Err(CryptoError::UnsupportedPlatform)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn load_encrypted(&self, _address: &str, _passphrase: &[u8]) -> CryptoResult<Identity> {
        Err(CryptoError::UnsupportedPlatform)
    }

    pub fn load_or_create_encrypted(
        &self,
        address: &str,
        passphrase: &[u8],
    ) -> CryptoResult<Identity> {
        match self.load_encrypted(address, passphrase) {
            Ok(identity) => Ok(identity),

            Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                match self.create_encrypted(address, passphrase) {
                    Ok(identity) => Ok(identity),

                    Err(CryptoError::IdentityAlreadyExists) => {
                        self.load_encrypted(address, passphrase)
                    }

                    Err(error) => Err(error),
                }
            }

            Err(error) => Err(error),
        }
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

    #[cfg(target_os = "linux")]
    fn read_identity(&self, address: &str) -> CryptoResult<Zeroizing<Vec<u8>>> {
        use crate::encryption::ENCRYPTED_IDENTITY_SIZE;

        let filename = Self::filename(address)?;

        let directory = secure::open_directory(&self.root)?;

        let mut file = secure::open_identity(&directory, &filename)?;

        let size = file.metadata()?.len();

        if size == 0 || size > ENCRYPTED_IDENTITY_SIZE as u64 {
            return Err(CryptoError::InvalidIdentity);
        }

        let mut bytes = Zeroizing::new(vec![0u8; size as usize]);

        file.read_exact(&mut bytes[..])?;

        let mut extra = Zeroizing::new([0u8; 1]);

        if file.read(&mut extra[..])? != 0 {
            return Err(CryptoError::InvalidIdentity);
        }

        secure::validate_identity_file(&file)?;

        if file.metadata()?.len() != size {
            return Err(CryptoError::InvalidIdentity);
        }

        Ok(bytes)
    }

    #[cfg(target_os = "linux")]
    pub fn format(&self, address: &str) -> CryptoResult<IdentityFormat> {
        let bytes = self.read_identity(address)?;

        format::detect_format(&bytes[..])
    }

    #[cfg(not(target_os = "linux"))]
    pub fn format(&self, _address: &str) -> CryptoResult<IdentityFormat> {
        Err(CryptoError::UnsupportedPlatform)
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
