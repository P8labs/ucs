use std::{path::Path, process::Stdio, time::Duration};

use tokio::process::Command;
use uuid::Uuid;

use crate::{RuntimeError, RuntimeResult};

use super::ResourceLimits;

const SYSTEMD_RUN: &str = "/usr/bin/systemd-run";
const SYSTEMCTL: &str = "/usr/bin/systemctl";

const CLEANUP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct ResourceScope {
    unit: String,
}

impl ResourceScope {
    pub fn new(instance_id: Uuid) -> RuntimeResult<Self> {
        if !Path::new(SYSTEMD_RUN).is_file() || !Path::new(SYSTEMCTL).is_file() {
            return Err(RuntimeError::ResourceBackendUnavailable);
        }

        Ok(Self {
            unit: format!("ucs-plugin-{instance_id}.scope"),
        })
    }

    pub fn unit(&self) -> &str {
        &self.unit
    }
}

impl ResourceScope {
    pub fn wrap(&self, sandbox: &Command, limits: &ResourceLimits) -> Command {
        let original = sandbox.as_std();

        let mut command = Command::new(SYSTEMD_RUN);

        command
            .env_clear()
            .args(["--user", "--scope", "--quiet", "--collect"])
            .arg(format!("--unit={}", self.unit,));

        for property in limits.properties() {
            command.arg(format!("--property={property}"));
        }

        // Preserve the environment explicitly configured
        // for the sandbox.
        for (key, value) in original.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            }
        }

        // Required for communication with the user manager.
        for key in ["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }

        command
            .arg("--")
            .arg(original.get_program())
            .args(original.get_args())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        command
    }

    pub async fn stop(&self) -> RuntimeResult<()> {
        let mut command = Command::new(SYSTEMCTL);

        command
            .args(["--user", "stop", self.unit.as_str()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let result = tokio::time::timeout(CLEANUP_TIMEOUT, command.status())
            .await
            .map_err(|_| RuntimeError::ScopeCleanupFailed)?
            .map_err(|_| RuntimeError::ScopeCleanupFailed)?;

        if result.success() {
            return Ok(());
        }

        // A collected scope may already be gone.
        let output = tokio::time::timeout(
            CLEANUP_TIMEOUT,
            Command::new(SYSTEMCTL)
                .args([
                    "--user",
                    "show",
                    "--property=LoadState",
                    "--value",
                    self.unit.as_str(),
                ])
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| RuntimeError::ScopeCleanupFailed)?
        .map_err(|_| RuntimeError::ScopeCleanupFailed)?;

        if output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "not-found"
        {
            return Ok(());
        }

        Err(RuntimeError::ScopeCleanupFailed)
    }
}

impl Drop for ResourceScope {
    fn drop(&mut self) {
        let unit = self.unit.clone();

        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut command = Command::new(SYSTEMCTL);

                command
                    .args(["--user", "stop", unit.as_str()])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);

                let _ = tokio::time::timeout(CLEANUP_TIMEOUT, command.status()).await;
            });
        }
    }
}
