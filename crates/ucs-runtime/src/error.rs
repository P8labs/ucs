use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("Resource enforcement backend unavailable")]
    ResourceBackendUnavailable,

    #[error("Invalid resource limits")]
    InvalidResourceLimits,

    #[error("Failed to stop plugin resource scope")]
    ScopeCleanupFailed,

    #[error("Sandbox backend is unavailable")]
    SandboxUnavailable,

    #[error("Sandbox environment verification failed")]
    SandboxVerificationFailed,

    #[error("Invalid sandbox configuration")]
    InvalidSandboxConfig,

    #[error("Plugin permission denied: {0}")]
    PermissionDenied(&'static str),

    #[error("Plugin capability denied: {0:?}")]
    CapabilityDenied(ucs_models::Capability),

    #[error("Plugin approval does not match the manifest")]
    InvalidApproval,

    #[error("Plugin advertised an undeclared capability")]
    UndeclaredCapability,

    #[error("Failed to generate authentication token")]
    TokenGenerationFailed,

    #[error("Invalid authentication token")]
    InvalidToken,
    #[error("Plugin is already registered")]
    PluginAlreadyRegistered,

    #[error("Plugin is not registered")]
    PluginNotRegistered,

    #[error("Plugin is already running or starting")]
    PluginAlreadyRunning,

    #[error("Plugin worker failed")]
    PluginWorkerFailed,
    #[error("Plugin startup timed out")]
    StartupTimeout,

    #[error("Plugin exited before becoming ready")]
    EarlyProcessExit,

    #[error("Plugin connection failed during startup")]
    StartupConnectionFailed,

    #[error("Invalid supervisor configuration")]
    InvalidSupervisorConfig,

    #[error("Plugin server task failed")]
    ServerTaskFailed,

    #[error("Plugin server shutdown timed out")]
    ServerShutdownTimeout,

    #[error("Manifest parsing failed: {0}")]
    ManifestParse(#[from] toml::de::Error),

    #[error("Invalid plugin manifest: {0}")]
    InvalidManifest(String),

    #[error("Invalid plugin entrypoint")]
    InvalidEntrypoint,

    #[error("Plugin is not ready")]
    NotReady,

    #[error("Too many pending commands")]
    TooManyPendingCommands,

    #[error("Command timed out")]
    CommandTimeout,

    #[error("Command is reserved for the connection handler")]
    ReservedCommand,

    #[error("Unexpected command response")]
    UnexpectedResponse,

    #[error("Plugin rejected command ({code}): {message}")]
    CommandRejected { code: i32, message: String },

    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Transport error: {0}")]
    Transport(#[from] tonic::transport::Error),

    #[error("gRPC error: {0}")]
    Grpc(#[from] tonic::Status),

    #[error("Socket already exists")]
    SocketAlreadyExists,

    #[error("Invalid socket directory")]
    InvalidSocketDirectory,

    #[error("Connection timed out")]
    Timeout,

    #[error("Plugin disconnected")]
    Disconnected,

    #[error("Protocol violation: {0}")]
    Protocol(String),
}

pub type RuntimeResult<T> = Result<T, RuntimeError>;
