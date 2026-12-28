use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

use hyper_util::rt::TokioIo;

use tokio::net::{UnixListener, UnixStream};

use tokio_stream::wrappers::UnixListenerStream;

use tonic::transport::{Channel, Endpoint};

use tower::service_fn;

use crate::error::{RuntimeError, RuntimeResult};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct UnixSocket {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl UnixSocket {
    pub fn bind(path: impl AsRef<Path>) -> RuntimeResult<(Self, UnixListenerStream)> {
        let path = path.as_ref().to_path_buf();

        let parent = path.parent().ok_or(RuntimeError::InvalidSocketDirectory)?;

        let metadata = fs::symlink_metadata(parent)?;

        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return Err(RuntimeError::InvalidSocketDirectory);
        }

        match fs::symlink_metadata(&path) {
            Ok(_) => {
                return Err(RuntimeError::SocketAlreadyExists);
            }

            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}

            Err(error) => return Err(error.into()),
        }

        let listener = UnixListener::bind(&path)?;

        let metadata = fs::symlink_metadata(&path)?;

        let socket = Self {
            path,
            device: metadata.dev(),
            inode: metadata.ino(),
        };

        fs::set_permissions(&socket.path, fs::Permissions::from_mode(0o600))?;

        let incoming = UnixListenerStream::new(listener);

        Ok((socket, incoming))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for UnixSocket {
    fn drop(&mut self) {
        let Ok(metadata) = fs::symlink_metadata(&self.path) else {
            return;
        };

        if metadata.dev() == self.device && metadata.ino() == self.inode {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub async fn connect(path: impl AsRef<Path>) -> RuntimeResult<Channel> {
    let path = path.as_ref().to_path_buf();

    let endpoint = Endpoint::from_static("http://[::]:50051").connect_timeout(CONNECT_TIMEOUT);

    let connector = service_fn(move |_| {
        let path = path.clone();

        async move {
            let stream = UnixStream::connect(path).await?;

            Ok::<_, std::io::Error>(TokioIo::new(stream))
        }
    });

    let channel = tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect_with_connector(connector))
        .await
        .map_err(|_| RuntimeError::Timeout)??;

    Ok(channel)
}
