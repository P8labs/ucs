#![cfg(target_os = "linux")]

use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

use ucs_runtime::{
    RuntimeError,
    events::EventBus,
    manifest::{LoadedPlugin, load_plugin},
    security::PluginApproval,
    supervisor::{PluginProcess, SupervisorConfig},
};

const MANIFEST: &str = r#"
manifest_version = 1

[plugin]
id = "org.ucs.test"
name = "Test Plugin"
version = "0.1.0"
api_versions = [1]

[runtime]
type = "native"
entrypoint = "plugin"

[capabilities]
provides = []
"#;

fn create_plugin(root: &Path, script: &str) -> LoadedPlugin {
    let directory = root.join("package");

    fs::create_dir_all(&directory).unwrap();

    fs::write(directory.join("plugin.toml"), MANIFEST).unwrap();

    let executable = directory.join("plugin");

    fs::write(&executable, script).unwrap();

    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();

    load_plugin(directory).unwrap()
}

fn config(root: &Path) -> SupervisorConfig {
    let mut config = SupervisorConfig::new(root.join("runtime"), root.join("data"));

    config.startup_timeout = Duration::from_millis(500);

    config.shutdown_timeout = Duration::from_secs(1);

    config
}

#[tokio::test]
#[ignore = "Requires Bubblewrap and Linux namespaces"]
async fn detects_early_process_exit() {
    let root = tempfile::tempdir().unwrap();

    let plugin = create_plugin(root.path(), "#!/bin/sh\nexit 1\n");
    let approval = PluginApproval::denied(&plugin.manifest);
    let result =
        PluginProcess::spawn(&plugin, &approval, config(root.path()), EventBus::default()).await;

    assert!(matches!(result, Err(RuntimeError::EarlyProcessExit)));
}

#[tokio::test]
#[ignore = "Requires Bubblewrap and Linux namespaces"]
async fn enforces_startup_timeout() {
    let root = tempfile::tempdir().unwrap();

    let plugin = create_plugin(root.path(), "#!/bin/sh\nexec /bin/sleep 60\n");
    let approval = PluginApproval::denied(&plugin.manifest);
    let result =
        PluginProcess::spawn(&plugin, &approval, config(root.path()), EventBus::default()).await;

    assert!(matches!(result, Err(RuntimeError::StartupTimeout)));
}

#[tokio::test]
#[ignore = "Requires Bubblewrap and Linux namespaces"]
async fn cleans_up_failed_instance() {
    let root = tempfile::tempdir().unwrap();

    let plugin = create_plugin(root.path(), "#!/bin/sh\nexit 1\n");

    let config = config(root.path());

    let runtime_directory = config.runtime_directory.clone();
    let approval = PluginApproval::denied(&plugin.manifest);
    let result = PluginProcess::spawn(&plugin, &approval, config, EventBus::default()).await;

    assert!(result.is_err());

    assert_eq!(fs::read_dir(runtime_directory).unwrap().count(), 0,);
}

#[tokio::test]
#[ignore = "Requires Bubblewrap and Linux namespaces"]
async fn rejects_invalid_executable() {
    let root = tempfile::tempdir().unwrap();

    let plugin = create_plugin(root.path(), "invalid executable format");
    let approval = PluginApproval::denied(&plugin.manifest);
    let result =
        PluginProcess::spawn(&plugin, &approval, config(root.path()), EventBus::default()).await;

    assert!(matches!(result, Err(RuntimeError::EarlyProcessExit)));
}

#[tokio::test]
#[ignore = "Requires Bubblewrap and Linux namespaces"]
async fn runtime_directory_is_private() {
    let root = tempfile::tempdir().unwrap();

    let plugin = create_plugin(root.path(), "#!/bin/sh\nexit 1\n");

    let config = config(root.path());
    let approval = PluginApproval::denied(&plugin.manifest);
    let runtime_directory = config.runtime_directory.clone();

    let _ = PluginProcess::spawn(&plugin, &approval, config, EventBus::default()).await;

    let permissions = fs::metadata(runtime_directory)
        .unwrap()
        .permissions()
        .mode();

    assert_eq!(permissions & 0o777, 0o700,);
}
