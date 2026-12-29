use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::process::Command;

use crate::{
    RuntimeError, RuntimeResult,
    sandbox::{
        SandboxConfig,
        paths::{DATA_DIRECTORY, PLUGIN_DIRECTORY, SOCKET_DIRECTORY, SOCKET_PATH, TEMP_DIRECTORY},
        sandbox_entrypoint, validate_config,
    },
};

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

    pub fn command(&self, config: &SandboxConfig, args: &[String]) -> RuntimeResult<Command> {
        validate_config(config)?;

        let entrypoint = sandbox_entrypoint(config)?;

        let mut command = Command::new(&self.executable);

        command
            .env_clear()
            .kill_on_drop(true)
            // Namespace isolation.
            .arg("--unshare-all")
            // Process lifecycle.
            .arg("--die-with-parent")
            .arg("--new-session")
            // Drop Linux capabilities.
            .args(["--cap-drop", "ALL"]);

        if config.permissions.network {
            command.arg("--share-net");
        }

        Self::mount_system_runtime(&mut command);

        Self::mount_plugin_resources(&mut command, config);

        if config.permissions.network {
            Self::mount_network_configuration(&mut command);
        }

        command
            .args(["--chdir", PLUGIN_DIRECTORY])
            .args(["--setenv", "PATH", "/usr/bin:/bin"])
            .args(["--setenv", "LANG", "C.UTF-8"])
            .args(["--setenv", "HOME", DATA_DIRECTORY])
            .args(["--setenv", "TMPDIR", TEMP_DIRECTORY])
            .args(["--unsetenv", "XDG_RUNTIME_DIR"])
            .args(["--unsetenv", "DBUS_SESSION_BUS_ADDRESS"])
            .arg("--")
            .arg(entrypoint)
            .args(args);

        Ok(command)
    }

    fn mount_system_runtime(command: &mut Command) {
        command.args([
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
            "--dir",
            "/etc",
            "--ro-bind-try",
            "/etc/ld.so.cache",
            "/etc/ld.so.cache",
            "--ro-bind-try",
            "/etc/ssl/certs",
            "/etc/ssl/certs",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            TEMP_DIRECTORY,
            "--dir",
            "/run",
        ]);
    }

    fn mount_plugin_resources(command: &mut Command, config: &SandboxConfig) {
        command
            .arg("--ro-bind")
            .arg(&config.package_directory)
            .arg(PLUGIN_DIRECTORY)
            .arg("--bind")
            .arg(&config.data_directory)
            .arg(DATA_DIRECTORY)
            .args(["--dir", SOCKET_DIRECTORY])
            .arg("--ro-bind")
            .arg(&config.socket_path)
            .arg(SOCKET_PATH);
    }

    fn mount_network_configuration(command: &mut Command) {
        command.args([
            "--ro-bind-try",
            "/etc/resolv.conf",
            "/etc/resolv.conf",
            "--ro-bind-try",
            "/etc/hosts",
            "/etc/hosts",
            "--ro-bind-try",
            "/etc/nsswitch.conf",
            "/etc/nsswitch.conf",
        ]);
    }
}
