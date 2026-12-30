use std::{fs::File, io, os::unix::fs::MetadataExt, path::Path};

use rustix::{
    fs::{Mode, OFlags, open, openat},
    process::geteuid,
};

use crate::{CryptoError, CryptoResult};

fn validate_directory(directory: &File) -> CryptoResult<()> {
    let metadata = directory.metadata()?;

    if !metadata.is_dir() {
        return Err(CryptoError::UnsafeIdentityDirectory);
    }

    if metadata.uid() != geteuid().as_raw() {
        return Err(CryptoError::InvalidFileOwnership);
    }

    if metadata.mode() & 0o7777 != 0o700 {
        return Err(CryptoError::InvalidFilePermissions);
    }

    Ok(())
}

pub(super) fn open_directory(path: &Path) -> CryptoResult<File> {
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io::Error::from)?;

    let directory = File::from(fd);

    validate_directory(&directory)?;

    Ok(directory)
}

pub(super) fn validate_identity_file(file: &File) -> CryptoResult<()> {
    let metadata = file.metadata()?;

    if !metadata.is_file() {
        return Err(CryptoError::UnsafeIdentityFile);
    }

    if metadata.uid() != geteuid().as_raw() {
        return Err(CryptoError::InvalidFileOwnership);
    }

    if metadata.mode() & 0o7777 != 0o600 {
        return Err(CryptoError::InvalidFilePermissions);
    }

    if metadata.nlink() != 1 {
        return Err(CryptoError::InvalidLinkCount);
    }

    Ok(())
}

pub(super) fn open_identity(directory: &File, filename: &str) -> CryptoResult<File> {
    let fd = openat(
        directory,
        filename,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(io::Error::from)?;

    let file = File::from(fd);

    validate_identity_file(&file)?;

    Ok(file)
}

pub(super) fn create_identity(directory: &File, filename: &str) -> CryptoResult<File> {
    let fd = openat(
        directory,
        filename,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(io::Error::from)?;

    let file = File::from(fd);

    validate_identity_file(&file)?;

    Ok(file)
}
