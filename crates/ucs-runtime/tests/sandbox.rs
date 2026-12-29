#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::Path,
    process::Stdio,
};

use ucs_runtime::{
    RuntimeError,
    manifest::ResourceConfig,
    sandbox::{Bubblewrap, SandboxBackend, SandboxConfig, sandbox_entrypoint, validate_config},
    security::PermissionGrant,
};

fn create_config(root: &Path, script: &str, network: bool) -> (SandboxConfig, UnixListener) {
    let package = root.join("package");
    let data = root.join("data");
    let runtime = root.join("runtime");

    fs::create_dir_all(&package).unwrap();
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&runtime).unwrap();

    let entrypoint = package.join("plugin");

    fs::write(&entrypoint, script).unwrap();

    fs::set_permissions(&entrypoint, fs::Permissions::from_mode(0o700)).unwrap();

    let socket_path = runtime.join("ipc.sock");

    let listener = UnixListener::bind(&socket_path).unwrap();

    let config = SandboxConfig {
        package_directory: package,

        entrypoint,

        data_directory: data,

        socket_path,

        permissions: PermissionGrant {
            network,
            persistent_storage: false,
        },

        resources: ResourceConfig::default(),
    };

    (config, listener)
}

#[test]
fn translates_sandbox_entrypoint() {
    let root = tempfile::tempdir().unwrap();

    let (config, _listener) = create_config(root.path(), "#!/bin/sh\nexit 0\n", false);

    assert_eq!(
        sandbox_entrypoint(&config).unwrap(),
        std::path::PathBuf::from("/plugin/plugin"),
    );
}

#[test]
fn rejects_external_entrypoint() {
    let root = tempfile::tempdir().unwrap();

    let (mut config, _listener) = create_config(root.path(), "#!/bin/sh\nexit 0\n", false);

    config.entrypoint = std::path::PathBuf::from("/bin/true");

    assert!(matches!(
        validate_config(&config),
        Err(RuntimeError::InvalidSandboxConfig)
    ));
}

#[test]
fn rejects_regular_file_as_socket() {
    let root = tempfile::tempdir().unwrap();

    let (mut config, _listener) = create_config(root.path(), "#!/bin/sh\nexit 0\n", false);
    let invalid = root.path().join("not-a-socket");
    fs::write(&invalid, "invalid").unwrap();

    config.socket_path = invalid;

    assert!(matches!(
        validate_config(&config),
        Err(RuntimeError::InvalidSandboxConfig)
    ));
}

#[test]
fn rejects_overlapping_storage() {
    let root = tempfile::tempdir().unwrap();

    let (mut config, _listener) = create_config(root.path(), "#!/bin/sh\nexit 0\n", false);

    config.data_directory = config.package_directory.clone();

    assert!(matches!(
        validate_config(&config),
        Err(RuntimeError::InvalidSandboxConfig)
    ));
}

#[test]
fn isolates_network_when_denied() {
    let root = tempfile::tempdir().unwrap();

    let (config, _listener) = create_config(root.path(), "#!/bin/sh\nexit 0\n", false);

    let sandbox = Bubblewrap::new("/bin/true").unwrap();

    let command = sandbox.command(&config, &[]).unwrap();

    let args: Vec<_> = command.as_std().get_args().collect();

    assert!(args.iter().any(|arg| { *arg == "--unshare-all" }));

    assert!(!args.iter().any(|arg| { *arg == "--share-net" }));
}

#[test]
fn shares_network_when_approved() {
    let root = tempfile::tempdir().unwrap();

    let (config, _listener) = create_config(root.path(), "#!/bin/sh\nexit 0\n", true);

    let sandbox = Bubblewrap::new("/bin/true").unwrap();

    let command = sandbox.command(&config, &[]).unwrap();

    let args: Vec<_> = command.as_std().get_args().collect();

    assert!(args.iter().any(|arg| { *arg == "--share-net" }));
}

#[tokio::test]
#[ignore = "Requires Bubblewrap"]
async fn enforces_filesystem_isolation() {
    let root = tempfile::tempdir().unwrap();

    let secret = root.path().join("host-secret");

    fs::write(&secret, "private host data").unwrap();

    let script = r#"#!/bin/sh
set -eu

test ! -e "$1"

test -S /run/ucs/ipc.sock

echo "sandbox data" > /data/result

echo "temporary data" > /tmp/result

if touch /plugin/forbidden 2>/dev/null; then
    exit 1
fi
"#;

    let (config, _listener) = create_config(root.path(), script, false);

    let sandbox = Bubblewrap::discover().unwrap();

    let args = vec![secret.to_string_lossy().into_owned()];

    let mut command = sandbox.command(&config, &args).unwrap();

    let result = tokio::time::timeout(std::time::Duration::from_secs(10), command.status())
        .await
        .unwrap()
        .unwrap();

    assert!(result.success());

    assert_eq!(
        fs::read_to_string(config.data_directory.join("result"),)
            .unwrap()
            .trim(),
        "sandbox data",
    );

    assert!(!config.package_directory.join("forbidden").exists());
}

#[tokio::test]
#[ignore = "Requires Bubblewrap"]
async fn enforces_network_namespace_isolation() {
    let root = tempfile::tempdir().unwrap();

    let script = r#"#!/bin/sh
set -eu
readlink /proc/self/ns/net
"#;

    let host_namespace = fs::read_link("/proc/self/ns/net").unwrap();

    let (config, _listener) = create_config(root.path(), script, false);

    let sandbox = Bubblewrap::discover().unwrap();

    let mut command = sandbox.command(&config, &[]).unwrap();

    command.stdout(Stdio::piped());

    let output = tokio::time::timeout(std::time::Duration::from_secs(10), command.output())
        .await
        .unwrap()
        .unwrap();

    assert!(output.status.success());

    let namespace = String::from_utf8(output.stdout).unwrap();

    assert_ne!(namespace.trim(), host_namespace.to_str().unwrap(),);
}

#[tokio::test]
#[ignore = "Requires Bubblewrap"]
async fn preserves_approved_network_namespace() {
    let root = tempfile::tempdir().unwrap();

    let script = r#"#!/bin/sh
set -eu
readlink /proc/self/ns/net
"#;

    let host_namespace = fs::read_link("/proc/self/ns/net").unwrap();

    let (config, _listener) = create_config(root.path(), script, true);

    let sandbox = Bubblewrap::discover().unwrap();

    let mut command = sandbox.command(&config, &[]).unwrap();

    command.stdout(Stdio::piped());

    let output = tokio::time::timeout(std::time::Duration::from_secs(10), command.output())
        .await
        .unwrap()
        .unwrap();

    assert!(output.status.success());

    let namespace = String::from_utf8(output.stdout).unwrap();

    assert_eq!(namespace.trim(), host_namespace.to_str().unwrap(),);
}

#[test]
fn rejects_missing_sandbox_executable() {
    let root = tempfile::tempdir().unwrap();

    let result = Bubblewrap::new(root.path().join("missing-bwrap"));

    assert!(matches!(result, Err(RuntimeError::SandboxUnavailable)));
}

#[test]
fn rejects_directory_as_executable() {
    let root = tempfile::tempdir().unwrap();

    let result = Bubblewrap::new(root.path());

    assert!(matches!(result, Err(RuntimeError::SandboxUnavailable)));
}

#[test]
fn reports_configured_backend() {
    let sandbox = Bubblewrap::new("/bin/true").unwrap();

    assert_eq!(
        sandbox.backend(),
        SandboxBackend::Bubblewrap {
            executable: std::fs::canonicalize("/bin/true").unwrap(),
        },
    );
}

#[tokio::test]
async fn rejects_failed_sandbox_verification() {
    let sandbox = Bubblewrap::new("/bin/false").unwrap();

    assert!(matches!(
        sandbox.verify().await,
        Err(RuntimeError::SandboxVerificationFailed)
    ));
}

#[tokio::test]
#[ignore = "Requires Bubblewrap and Linux namespace support"]
async fn verifies_real_sandbox() {
    let sandbox = Bubblewrap::discover().unwrap();

    sandbox.verify().await.unwrap();
}
