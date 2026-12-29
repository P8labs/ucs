use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
};

use tempfile::TempDir;

use tokio::{process::Child, sync::oneshot, task::JoinHandle};

use tonic::transport::Server;

use ucs_plugin_protocol::{
    MAX_GRPC_MESSAGE_SIZE,
    v1::{ShutdownRequest, host_command, plugin_host_server::PluginHostServer},
};

use crate::{
    RuntimeError, RuntimeResult,
    connection::{ConnectionConfig, ConnectionState, PluginConnectionService},
    events::EventBus,
    manifest::LoadedPlugin,
    sandbox::{Bubblewrap, ResourceLimits, ResourceScope, SandboxConfig, paths},
    security::{AuthorizationPolicy, InstanceAuth, InstanceToken, PluginApproval},
    transport::unix::UnixSocket,
};

use super::{ProcessState, SupervisorConfig};

type ServerTask = JoinHandle<Result<(), tonic::transport::Error>>;

pub struct PluginProcess {
    plugin_id: String,
    child: Child,
    service: PluginConnectionService,
    state: ProcessState,
    socket_path: PathBuf,
    shutdown_tx: Option<oneshot::Sender<()>>,
    server_task: Option<ServerTask>,
    config: SupervisorConfig,
    resource_scope: ResourceScope,
    _runtime_directory: TempDir,
    _ephemeral_data: Option<TempDir>,
}

impl PluginProcess {
    pub async fn spawn(
        plugin: &LoadedPlugin,
        approval: &PluginApproval,
        config: SupervisorConfig,
        event_bus: EventBus,
    ) -> RuntimeResult<Self> {
        let policy = AuthorizationPolicy::new(&plugin.manifest, approval)?;
        let permissions = policy.permissions().clone();
        let runtime_directory = create_runtime_directory(&config.runtime_directory)?;
        let socket_path = runtime_directory.path().join("ipc.sock");
        let plugin_id = plugin.manifest.plugin.id.clone();

        let (data_directory, ephemeral_data) = if policy.permissions().persistent_storage {
            let path = ensure_private_directory(&config.data_directory.join(&plugin_id))?;

            (path, None)
        } else {
            let directory = tempfile::Builder::new()
                .prefix("data-")
                .tempdir_in(runtime_directory.path())?;

            fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700))?;

            (directory.path().to_path_buf(), Some(directory))
        };

        let connection_config = ConnectionConfig::new(&plugin_id, paths::DATA_DIRECTORY);

        let instance_id = connection_config.instance_id.to_string();

        let host_version = connection_config.host_version.clone();

        let token = InstanceToken::generate()?;
        let token_hex = token.to_hex();
        let auth = InstanceAuth::new(connection_config.instance_id, token);

        let resource_scope = ResourceScope::new(connection_config.instance_id)?;
        let resource_limits = ResourceLimits::new(&plugin.manifest.resources)?;

        let service = PluginConnectionService::new(connection_config, auth, policy, event_bus);

        let (socket, incoming) = UnixSocket::bind(&socket_path)?;

        let grpc_service = PluginHostServer::new(service.clone())
            .max_decoding_message_size(MAX_GRPC_MESSAGE_SIZE)
            .max_encoding_message_size(MAX_GRPC_MESSAGE_SIZE);

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        let sandbox = Bubblewrap::discover()?;

        let sandbox_config = SandboxConfig {
            package_directory: plugin.directory.clone(),
            entrypoint: plugin.entrypoint.clone(),
            data_directory: data_directory.clone(),
            socket_path: socket_path.clone(),
            permissions,
            resources: plugin.manifest.resources.clone(),
        };

        let mut command = sandbox.command(&sandbox_config, &plugin.manifest.runtime.args)?;

        command
            .env("UCS_PLUGIN_ID", &plugin_id)
            .env("UCS_INSTANCE_ID", &instance_id)
            .env("UCS_INSTANCE_TOKEN", token_hex.as_str())
            .env("UCS_SOCKET_PATH", paths::SOCKET_PATH)
            .env("UCS_DATA_DIR", paths::DATA_DIRECTORY)
            .env("UCS_HOST_VERSION", &host_version)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let mut scoped_command = resource_scope.wrap(&command, &resource_limits);

        scoped_command
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());

        let child = scoped_command.spawn()?;

        tracing::info!(
            host_socket = %socket_path.display(),
            socket_exists = socket_path.exists(),
            sandbox_socket = paths::SOCKET_PATH,
            "Launching sandboxed plugin"
        );

        drop(scoped_command);
        drop(command);
        drop(token_hex);

        let server_task = tokio::spawn(async move {
            let _socket = socket;

            Server::builder()
                .add_service(grpc_service)
                .serve_with_incoming_shutdown(incoming, async {
                    let _ = shutdown_rx.await;
                })
                .await
        });

        let mut process = Self {
            plugin_id,
            child,
            service,
            state: ProcessState::Starting,
            socket_path,
            _runtime_directory: runtime_directory,
            _ephemeral_data: ephemeral_data,
            shutdown_tx: Some(shutdown_tx),
            server_task: Some(server_task),
            config,
            resource_scope,
        };

        if let Err(error) = process.wait_until_ready().await {
            let _ = process.terminate().await;
            return Err(error);
        }

        process.state = ProcessState::Running;

        Ok(process)
    }
}

impl PluginProcess {
    async fn wait_until_ready(&mut self) -> RuntimeResult<()> {
        let mut connection = self.service.subscribe_state();

        let startup_timeout = self.config.startup_timeout;

        let operation = async {
            loop {
                let state = *connection.borrow();

                match state {
                    ConnectionState::Ready => {
                        if self.child.try_wait()?.is_some() {
                            return Err(RuntimeError::EarlyProcessExit);
                        }

                        return Ok(());
                    }

                    ConnectionState::Disconnected => {
                        return Err(RuntimeError::StartupConnectionFailed);
                    }

                    _ => {}
                }

                tokio::select! {
                    result = self.child.wait() => {
                        result?;

                        return Err(
                            RuntimeError::EarlyProcessExit,
                        );
                    }

                    result = connection.changed() => {
                        result.map_err(|_| {
                            RuntimeError::StartupConnectionFailed
                        })?;
                    }
                }
            }
        };

        tokio::time::timeout(startup_timeout, operation)
            .await
            .map_err(|_| RuntimeError::StartupTimeout)?
    }
}

impl PluginProcess {
    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    pub fn state(&self) -> ProcessState {
        self.state
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn connection(&self) -> &PluginConnectionService {
        &self.service
    }

    pub fn try_wait(&mut self) -> RuntimeResult<Option<ExitStatus>> {
        let status = self.child.try_wait()?;

        if let Some(status) = status {
            self.state = if status.success() {
                ProcessState::Stopped
            } else {
                ProcessState::Failed
            };
        }

        Ok(status)
    }

    pub async fn wait(&mut self) -> RuntimeResult<ExitStatus> {
        let status = self.child.wait().await?;

        self.state = if status.success() {
            ProcessState::Stopped
        } else {
            ProcessState::Failed
        };

        Ok(status)
    }
}

impl PluginProcess {
    pub async fn shutdown(&mut self) -> RuntimeResult<()> {
        self.state = ProcessState::Stopping;

        let deadline = tokio::time::Instant::now() + self.config.shutdown_timeout;

        let grace_period_ms = self
            .config
            .shutdown_timeout
            .as_millis()
            .min(u32::MAX as u128) as u32;

        if self.child.try_wait()?.is_none() && self.service.state() == ConnectionState::Ready {
            let request = host_command::Command::Shutdown(ShutdownRequest {
                reason: "Host requested shutdown".into(),
                grace_period_ms,
            });

            let _ = tokio::time::timeout_at(deadline, self.service.send_command(request)).await;
        }

        if self.child.try_wait()?.is_none() {
            match tokio::time::timeout_at(deadline, self.child.wait()).await {
                Ok(result) => {
                    result?;
                }

                Err(_) => {
                    self.child.kill().await?;
                }
            }
        }

        let result = self.stop_server().await;
        let scope_result = self.resource_scope.stop().await;

        let child_result = async {
            if self.child.try_wait()?.is_none() {
                self.child.kill().await?;
            }

            self.child.wait().await?;

            Ok::<(), RuntimeError>(())
        }
        .await;

        let server_result = self.stop_server().await;

        scope_result?;
        child_result?;
        server_result?;
        self.state = ProcessState::Stopped;

        result
    }

    pub async fn terminate(&mut self) -> RuntimeResult<()> {
        self.state = ProcessState::Stopping;

        let process_result = async {
            if self.child.try_wait()?.is_none() {
                self.child.kill().await?;
            }

            Ok::<(), RuntimeError>(())
        }
        .await;

        let server_result = self.stop_server().await;

        self.state = if process_result.is_ok() {
            ProcessState::Stopped
        } else {
            ProcessState::Failed
        };

        process_result?;

        server_result
    }

    async fn stop_server(&mut self) -> RuntimeResult<()> {
        if let Some(sender) = self.shutdown_tx.take() {
            let _ = sender.send(());
        }

        let Some(mut task) = self.server_task.take() else {
            return Ok(());
        };

        match tokio::time::timeout(self.config.server_shutdown_timeout, &mut task).await {
            Ok(Ok(Ok(()))) => Ok(()),

            Ok(Ok(Err(error))) => Err(error.into()),

            Ok(Err(_)) => Err(RuntimeError::ServerTaskFailed),

            Err(_) => {
                task.abort();

                let _ = task.await;

                Err(RuntimeError::ServerShutdownTimeout)
            }
        }
    }
}

impl Drop for PluginProcess {
    fn drop(&mut self) {
        let _ = self.child.start_kill();

        if let Some(sender) = self.shutdown_tx.take() {
            let _ = sender.send(());
        }

        if let Some(task) = self.server_task.take() {
            task.abort();
        }
    }
}

fn ensure_private_directory(path: &Path) -> RuntimeResult<PathBuf> {
    fs::create_dir_all(path)?;

    let metadata = fs::symlink_metadata(path)?;

    if !metadata.is_dir() {
        return Err(RuntimeError::InvalidSupervisorConfig);
    }

    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;

    Ok(fs::canonicalize(path)?)
}

fn create_runtime_directory(root: &Path) -> RuntimeResult<TempDir> {
    let root = ensure_private_directory(root)?;

    let directory = tempfile::Builder::new()
        .prefix("plugin-")
        .tempdir_in(root)?;

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700))?;

    Ok(directory)
}
