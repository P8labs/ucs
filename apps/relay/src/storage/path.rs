use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

use directories::ProjectDirs;

const DATABASE_FILENAME: &str = "ucs.db";

pub fn data_path() -> Result<PathBuf> {
    let directory = match env::var_os("UCS_RELAY_DATA_DIR") {
        Some(value) => {
            ensure!(!value.is_empty(), "UCS_RELAY_DATA_DIR cannot be empty");

            PathBuf::from(value)
        }

        None => {
            let directories = ProjectDirs::from("in", "P8labs", "ucs")
                .context("Unable to determine relay data directory")?;

            directories.data_local_dir().join("relay")
        }
    };

    ensure!(
        directory.is_absolute(),
        "Relay data directory must be absolute"
    );

    Ok(directory)
}

pub(super) fn database_path() -> Result<PathBuf> {
    let directory = match env::var_os("UCS_RELAY_DATA_DIR") {
        Some(value) => {
            ensure!(!value.is_empty(), "UCS_RELAY_DATA_DIR cannot be empty");

            PathBuf::from(value)
        }

        None => {
            let directories = ProjectDirs::from("in", "P8labs", "ucs")
                .context("Unable to determine relay data directory")?;

            directories.data_local_dir().join("relay")
        }
    };

    ensure!(
        directory.is_absolute(),
        "Relay data directory must be absolute"
    );

    initialize_directory(&directory)?;

    let path = directory.join(DATABASE_FILENAME);

    initialize_database_file(&path)?;

    for filename in ["ucs.db-wal", "ucs.db-shm", "ucs.db-journal"] {
        validate_optional_file(&directory.join(filename))?;
    }

    Ok(path)
}

#[cfg(target_os = "linux")]
fn initialize_directory(directory: &Path) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};

    if let Some(parent) = directory.parent() {
        fs::create_dir_all(parent)?;
    }

    match fs::DirBuilder::new().mode(0o700).create(directory) {
        Ok(()) => {}

        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}

        Err(error) => return Err(error.into()),
    }

    let metadata = fs::symlink_metadata(directory)?;

    ensure!(
        metadata.file_type().is_dir(),
        "Relay data path is not a directory"
    );

    ensure!(
        metadata.uid() == rustix::process::geteuid().as_raw(),
        "Invalid relay data directory ownership"
    );

    ensure!(
        metadata.mode() & 0o7777 == 0o700,
        "Relay data directory must have mode 0700"
    );

    Ok(())
}

#[cfg(target_os = "linux")]
fn initialize_database_file(path: &Path) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;

    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Ok(file) => {
            file.sync_all()?;

            if let Some(parent) = path.parent() {
                fs::File::open(parent)?.sync_all()?;
            }
        }

        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}

        Err(error) => return Err(error.into()),
    }

    validate_file(path)
}

#[cfg(target_os = "linux")]
fn validate_file(path: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;

    let metadata = fs::symlink_metadata(path)?;

    ensure!(
        metadata.file_type().is_file(),
        "Relay storage path is not a regular file"
    );

    ensure!(
        metadata.uid() == rustix::process::geteuid().as_raw(),
        "Invalid relay storage file ownership"
    );

    ensure!(
        metadata.mode() & 0o7777 == 0o600,
        "Relay storage file must have mode 0600"
    );

    ensure!(
        metadata.nlink() == 1,
        "Relay storage file has unexpected hard links"
    );

    Ok(())
}

#[cfg(target_os = "linux")]
fn validate_optional_file(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(_) => validate_file(path),

        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),

        Err(error) => Err(error.into()),
    }
}

#[cfg(not(target_os = "linux"))]
fn initialize_directory(_directory: &Path) -> Result<()> {
    anyhow::bail!("Secure relay storage requires Linux")
}

#[cfg(not(target_os = "linux"))]
fn initialize_database_file(_path: &Path) -> Result<()> {
    anyhow::bail!("Secure relay storage requires Linux")
}

#[cfg(not(target_os = "linux"))]
fn validate_optional_file(_path: &Path) -> Result<()> {
    anyhow::bail!("Secure relay storage requires Linux")
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn private_directory_is_created() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("relay");

        initialize_directory(&path).unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode();

        assert_eq!(mode & 0o7777, 0o700);
    }

    #[test]
    fn unsafe_directory_permissions_are_rejected() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("relay");

        fs::create_dir(&path).unwrap();

        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(initialize_directory(&path).is_err());
    }

    #[test]
    fn symbolic_link_directory_is_rejected() {
        let temporary = tempfile::tempdir().unwrap();

        let target = temporary.path().join("target");
        let link = temporary.path().join("relay");

        initialize_directory(&target).unwrap();

        symlink(&target, &link).unwrap();

        assert!(initialize_directory(&link).is_err());
    }

    #[test]
    fn database_file_has_private_permissions() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("ucs.db");

        initialize_database_file(&path).unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode();

        assert_eq!(mode & 0o7777, 0o600);
    }

    #[test]
    fn unsafe_database_permissions_are_rejected() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("ucs.db");

        initialize_database_file(&path).unwrap();

        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        assert!(initialize_database_file(&path).is_err());
    }

    #[test]
    fn symbolic_link_database_is_rejected() {
        let temporary = tempfile::tempdir().unwrap();

        let target = temporary.path().join("target.db");
        let link = temporary.path().join("ucs.db");

        initialize_database_file(&target).unwrap();

        symlink(&target, &link).unwrap();

        assert!(initialize_database_file(&link).is_err());
    }

    #[test]
    fn hard_link_database_is_rejected() {
        let temporary = tempfile::tempdir().unwrap();

        let original = temporary.path().join("ucs.db");
        let linked = temporary.path().join("linked.db");

        initialize_database_file(&original).unwrap();

        fs::hard_link(&original, &linked).unwrap();

        assert!(validate_file(&original).is_err());
        assert!(validate_file(&linked).is_err());
    }

    #[test]
    fn symbolic_link_sidecar_is_rejected() {
        let temporary = tempfile::tempdir().unwrap();

        let target = temporary.path().join("target");
        let sidecar = temporary.path().join("ucs.db-wal");

        initialize_database_file(&target).unwrap();

        symlink(&target, &sidecar).unwrap();

        assert!(validate_optional_file(&sidecar).is_err());
    }

    #[test]
    fn missing_sidecar_is_allowed() {
        let temporary = tempfile::tempdir().unwrap();

        let path = temporary.path().join("ucs.db-wal");

        assert!(validate_optional_file(&path).is_ok());
    }
}
