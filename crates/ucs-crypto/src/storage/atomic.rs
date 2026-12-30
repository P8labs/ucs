use std::{
    fs::File,
    io::{self, Write},
};

use rand_core::{OsRng, RngCore};

use rustix::fs::{AtFlags, RenameFlags, renameat_with, unlinkat};

use crate::{CryptoError, CryptoResult};

use super::secure;

const MAX_TEMP_ATTEMPTS: usize = 16;

struct TemporaryIdentity<'a> {
    directory: &'a File,
    filename: String,
    file: File,
    published: bool,
}

impl<'a> TemporaryIdentity<'a> {
    fn new(directory: &'a File) -> CryptoResult<Self> {
        for _ in 0..MAX_TEMP_ATTEMPTS {
            let mut random = [0u8; 16];

            OsRng
                .try_fill_bytes(&mut random)
                .map_err(|_| CryptoError::RandomnessUnavailable)?;

            let filename = format!(".identity-{}.tmp", hex::encode(random),);

            match secure::create_identity(directory, &filename) {
                Ok(file) => {
                    return Ok(Self {
                        directory,
                        filename,
                        file,
                        published: false,
                    });
                }

                Err(CryptoError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
                    continue;
                }

                Err(error) => return Err(error),
            }
        }

        Err(CryptoError::TemporaryFileUnavailable)
    }

    fn write(&mut self, bytes: &[u8]) -> CryptoResult<()> {
        self.file.write_all(bytes)?;

        secure::validate_identity_file(&self.file)?;

        self.file.sync_all()?;

        Ok(())
    }

    fn publish(mut self, destination: &str) -> CryptoResult<()> {
        let result = renameat_with(
            self.directory,
            self.filename.as_str(),
            self.directory,
            destination,
            RenameFlags::NOREPLACE,
        );

        match result {
            Ok(()) => {
                self.published = true;
            }

            Err(error) => {
                let error = io::Error::from(error);

                if error.kind() == io::ErrorKind::AlreadyExists {
                    return Err(CryptoError::IdentityAlreadyExists);
                }

                return Err(error.into());
            }
        }

        self.directory.sync_all()?;

        Ok(())
    }
}

impl Drop for TemporaryIdentity<'_> {
    fn drop(&mut self) {
        if self.published {
            return;
        }

        let _ = unlinkat(self.directory, self.filename.as_str(), AtFlags::empty());
    }
}

pub(super) fn write_identity(directory: &File, filename: &str, bytes: &[u8]) -> CryptoResult<()> {
    let mut temporary = TemporaryIdentity::new(directory)?;

    temporary.write(bytes)?;

    temporary.publish(filename)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    const PASSPHRASE: &[u8] = b"ucs-storage-test-passphrase";

    #[test]
    fn unpublished_identity_is_removed_on_drop() {
        let temporary = tempfile::tempdir().unwrap();

        let root = temporary.path().join("identities");

        crate::storage::IdentityStore::with_root(&root).unwrap();

        let directory = secure::open_directory(&root).unwrap();

        let filename;

        {
            let mut pending = TemporaryIdentity::new(&directory).unwrap();

            filename = pending.filename.clone();

            pending.file.write_all(&[1u8; 8]).unwrap();

            assert!(root.join(&filename).exists());

            assert!(!root.join("alice.com.key").exists());
        }

        assert!(!root.join(filename).exists());

        assert!(!root.join("alice.com.key").exists());
    }

    #[test]
    fn abandoned_temporary_file_is_not_an_identity() {
        let temporary = tempfile::tempdir().unwrap();

        let root = temporary.path().join("identities");

        let store = crate::storage::IdentityStore::with_root(&root).unwrap();

        let directory = secure::open_directory(&root).unwrap();

        let mut pending = TemporaryIdentity::new(&directory).unwrap();

        pending.file.write_all(&[1u8; 8]).unwrap();

        let filename = pending.filename.clone();

        // Simulate an abandoned temporary file.
        // This is not an actual process-crash test.
        pending.published = true;

        drop(pending);

        assert!(root.join(&filename).exists());

        assert!(!root.join("alice.com.key").exists());

        let identity = store.load_or_create("alice.com", PASSPHRASE).unwrap();

        assert_eq!(
            store.load("alice.com", PASSPHRASE).unwrap().public_key(),
            identity.public_key(),
        );

        fs::remove_file(root.join(filename)).unwrap();
    }
}
