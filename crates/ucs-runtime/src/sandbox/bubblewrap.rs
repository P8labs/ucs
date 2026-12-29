use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::process::Command;

use crate::{RuntimeError, RuntimeResult};

use super::SandboxBackend;

const VERIFICATION_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Bubblewrap {
    executable: PathBuf,
}

impl Bubblewrap {
    pub fn discover() -> RuntimeResult<Self> {
        for candidate in ["/usr/bin/bwrap", "/bin/bwrap"] {
            if Path::new(candidate).is_file() {
                return Self::new(candidate);
            }
        }

        Err(RuntimeError::SandboxUnavailable)
    }

    pub fn new(executable: impl AsRef<Path>) -> RuntimeResult<Self> {
        let executable =
            std::fs::canonicalize(executable).map_err(|_| RuntimeError::SandboxUnavailable)?;

        if !executable.is_file() {
            return Err(RuntimeError::SandboxUnavailable);
        }

        Ok(Self { executable })
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    pub fn backend(&self) -> SandboxBackend {
        SandboxBackend::Bubblewrap {
            executable: self.executable.clone(),
        }
    }
}

impl Bubblewrap {
    pub async fn verify(&self) -> RuntimeResult<()> {
        let mut command = Command::new(&self.executable);

        command
            .env_clear()
            .args([
                "--unshare-all",
                "--die-with-parent",
                "--ro-bind",
                "/usr",
                "/usr",
                "--ro-bind",
                "/bin",
                "/bin",
                "--ro-bind",
                "/lib",
                "/lib",
                "--ro-bind-try",
                "/lib64",
                "/lib64",
                "--proc",
                "/proc",
                "--dev",
                "/dev",
                "--tmpfs",
                "/tmp",
                "--",
                "/bin/true",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let result = tokio::time::timeout(VERIFICATION_TIMEOUT, command.status())
            .await
            .map_err(|_| RuntimeError::SandboxVerificationFailed)?
            .map_err(|_| RuntimeError::SandboxVerificationFailed)?;

        if !result.success() {
            return Err(RuntimeError::SandboxVerificationFailed);
        }

        Ok(())
    }
}
