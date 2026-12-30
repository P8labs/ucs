use std::{
    fs::File,
    io::{Read, Write},
    os::fd::OwnedFd,
};

use rand_core::{OsRng, RngCore};

use rustix::{
    fs::{self, AtFlags, FileType, Mode, OFlags, RenameFlags},
    io::Errno,
    process::geteuid,
};

use crate::encryption::key_protection::ENCRYPTED_KEY_SIZE;

use super::error::{KeyStoreError, KeyStoreResult};

pub(super) const KEY_FILENAME: &str = "storage.key";

const FILE_MODE: u32 = 0o600;

fn validate_file(file: &OwnedFd) -> KeyStoreResult<()> {
    let metadata = fs::fstat(file)?;

    if FileType::from_raw_mode(metadata.st_mode) != FileType::RegularFile {
        return Err(KeyStoreError::InvalidFile);
    }

    if metadata.st_uid != geteuid().as_raw() {
        return Err(KeyStoreError::InvalidFile);
    }

    if metadata.st_mode & 0o7777 != FILE_MODE {
        return Err(KeyStoreError::InvalidFile);
    }

    if metadata.st_nlink != 1 {
        return Err(KeyStoreError::InvalidFile);
    }

    Ok(())
}

pub(super) fn read_key(directory: &OwnedFd) -> KeyStoreResult<[u8; ENCRYPTED_KEY_SIZE]> {
    let file = match fs::openat(
        directory,
        KEY_FILENAME,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(file) => file,

        Err(Errno::NOENT) => {
            return Err(KeyStoreError::NotFound);
        }

        Err(error) => return Err(error.into()),
    };

    validate_file(&file)?;

    let metadata = fs::fstat(&file)?;

    if metadata.st_size != ENCRYPTED_KEY_SIZE as i64 {
        return Err(KeyStoreError::InvalidFile);
    }

    let mut file = File::from(file);

    let mut record = [0u8; ENCRYPTED_KEY_SIZE];

    file.read_exact(&mut record)?;

    let mut trailing = [0u8; 1];

    if file.read(&mut trailing)? != 0 {
        return Err(KeyStoreError::InvalidFile);
    }

    Ok(record)
}

fn temporary_filename() -> KeyStoreResult<String> {
    let mut random = [0u8; 16];

    OsRng
        .try_fill_bytes(&mut random)
        .map_err(|_| KeyStoreError::RandomGenerationFailed)?;

    Ok(format!(".storage-key-{}.tmp", hex::encode(random),))
}

struct TemporaryFile<'a> {
    directory: &'a OwnedFd,
    name: String,
    active: bool,
}

impl Drop for TemporaryFile<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = fs::unlinkat(self.directory, self.name.as_str(), AtFlags::empty());
        }
    }
}

pub(super) fn write_key(
    directory: &OwnedFd,
    record: &[u8; ENCRYPTED_KEY_SIZE],
) -> KeyStoreResult<()> {
    let name = temporary_filename()?;

    let file = fs::openat(
        directory,
        name.as_str(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )?;

    let mut temporary = TemporaryFile {
        directory,
        name,
        active: true,
    };

    // Enforce exact permissions independently of umask.
    fs::fchmod(&file, Mode::RUSR | Mode::WUSR)?;

    validate_file(&file)?;

    let mut file = File::from(file);

    file.write_all(record)?;
    file.sync_all()?;

    drop(file);

    match fs::renameat_with(
        directory,
        temporary.name.as_str(),
        directory,
        KEY_FILENAME,
        RenameFlags::NOREPLACE,
    ) {
        Ok(()) => {}

        Err(Errno::EXIST) => {
            return Err(KeyStoreError::AlreadyExists);
        }

        Err(error) => return Err(error.into()),
    }

    temporary.active = false;

    fs::fsync(directory)?;

    Ok(())
}
