use std::{os::fd::OwnedFd, path::Path};

use rustix::{
    fs::{self, FileType, Mode, OFlags},
    process::geteuid,
};

use super::error::{KeyStoreError, KeyStoreResult};

const DIRECTORY_MODE: u32 = 0o700;

pub(super) fn open_directory(path: &Path) -> KeyStoreResult<OwnedFd> {
    if !path.is_absolute() {
        return Err(KeyStoreError::InvalidDirectory);
    }

    let directory = fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;

    let metadata = fs::fstat(&directory)?;

    if FileType::from_raw_mode(metadata.st_mode) != FileType::Directory {
        return Err(KeyStoreError::InvalidDirectory);
    }

    if metadata.st_uid != geteuid().as_raw() {
        return Err(KeyStoreError::InvalidDirectory);
    }

    if metadata.st_mode & 0o7777 != DIRECTORY_MODE {
        return Err(KeyStoreError::InvalidDirectory);
    }

    Ok(directory)
}
