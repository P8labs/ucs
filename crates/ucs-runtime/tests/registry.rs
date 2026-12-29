#![cfg(target_os = "linux")]

use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

use ucs_runtime::{
    RuntimeError,
    manifest::{LoadedPlugin, RestartConfig, RestartPolicy, load_plugin},
    security::PluginApproval,
    supervisor::{
        PluginStatus, PluginSupervisor, ProcessState, SupervisorConfig, restart_delay,
        should_restart,
    },
};

fn create_plugin(root: &Path, id: &str, policy: &str, attempts: u32) -> LoadedPlugin {
    let directory = root.join(id);

    fs::create_dir_all(&directory).unwrap();

    let manifest = format!(
        r#"
manifest_version = 1

[plugin]
id = "{id}"
name = "Test Plugin"
version = "0.1.0"
api_versions = [1]

[runtime]
type = "native"
entrypoint = "plugin"

[capabilities]
provides = []

[restart]
policy = "{policy}"
max_attempts = {attempts}
backoff_ms = 100
"#
    );

    fs::write(directory.join("plugin.toml"), manifest).unwrap();

    let executable = directory.join("plugin");

    fs::write(&executable, "#!/bin/sh\nexit 1\n").unwrap();

    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();

    load_plugin(directory).unwrap()
}

fn supervisor(root: &Path) -> PluginSupervisor {
    let mut config = SupervisorConfig::new(root.join("runtime"), root.join("data"));

    config.startup_timeout = Duration::from_millis(500);

    config.shutdown_timeout = Duration::from_secs(1);

    PluginSupervisor::new(config)
}

async fn wait_for_state(
    supervisor: &PluginSupervisor,
    id: &str,
    state: ProcessState,
) -> PluginStatus {
    let mut status = supervisor.subscribe_status(id).unwrap();

    tokio::time::timeout(
        Duration::from_secs(5),
        status.wait_for(|status| status.state == state),
    )
    .await
    .unwrap()
    .unwrap()
    .clone()
}

#[test]
fn evaluates_restart_policy() {
    assert!(!should_restart(RestartPolicy::Never, true,));

    assert!(should_restart(RestartPolicy::OnFailure, true,));

    assert!(!should_restart(RestartPolicy::OnFailure, false,));

    assert!(should_restart(RestartPolicy::Always, false,));

    assert!(should_restart(RestartPolicy::Always, true,));
}

#[test]
fn calculates_exponential_backoff() {
    let config = RestartConfig {
        backoff_ms: 1000,

        ..RestartConfig::default()
    };

    assert_eq!(restart_delay(&config, 1), Duration::from_secs(1),);

    assert_eq!(restart_delay(&config, 2), Duration::from_secs(2),);

    assert_eq!(restart_delay(&config, 5), Duration::from_secs(16),);

    assert_eq!(restart_delay(&config, 100), Duration::from_secs(300),);
}

#[test]
fn registers_plugins() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let plugin = create_plugin(root.path(), "org.ucs.echo", "never", 0);
    let approval = PluginApproval::denied(&plugin.manifest);
    supervisor.register(plugin, approval).unwrap();

    assert_eq!(supervisor.list().len(), 1);

    let status = supervisor.status("org.ucs.echo").unwrap();

    assert_eq!(status.state, ProcessState::Stopped,);
}

#[test]
fn rejects_duplicate_registration() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let plugin = create_plugin(root.path(), "org.ucs.echo", "never", 0);

    let approval = PluginApproval::denied(&plugin.manifest);

    supervisor
        .register(plugin.clone(), approval.clone())
        .unwrap();

    assert!(matches!(
        supervisor.register(plugin, approval),
        Err(RuntimeError::PluginAlreadyRegistered)
    ));
}

#[tokio::test]
async fn rejects_unknown_plugin() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    assert!(matches!(
        supervisor.start("org.ucs.unknown").await,
        Err(RuntimeError::PluginNotRegistered)
    ));
}

#[tokio::test]
async fn enforces_restart_limit() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let id = "org.ucs.echo";

    let plugin = create_plugin(root.path(), id, "on-failure", 2);
    let approval = PluginApproval::denied(&plugin.manifest);
    supervisor.register(plugin, approval).unwrap();

    supervisor.start(id).await.unwrap();

    let status = wait_for_state(&supervisor, id, ProcessState::Failed).await;

    assert_eq!(status.restart_attempts, 2,);

    assert!(status.last_error.is_some());

    supervisor.shutdown_all().await.unwrap();
}

#[tokio::test]
async fn respects_never_restart_policy() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let id = "org.ucs.echo";

    let plugin = create_plugin(root.path(), id, "never", 5);

    let approval = PluginApproval::denied(&plugin.manifest);
    supervisor.register(plugin, approval).unwrap();

    supervisor.start(id).await.unwrap();

    let status = wait_for_state(&supervisor, id, ProcessState::Failed).await;

    assert_eq!(status.restart_attempts, 0,);

    supervisor.shutdown_all().await.unwrap();
}

#[tokio::test]
async fn stop_interrupts_backoff() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let id = "org.ucs.echo";

    let mut plugin = create_plugin(root.path(), id, "always", 10);

    plugin.manifest.restart.backoff_ms = 30_000;

    let approval = PluginApproval::denied(&plugin.manifest);
    supervisor.register(plugin, approval).unwrap();

    supervisor.start(id).await.unwrap();

    wait_for_state(&supervisor, id, ProcessState::Backoff).await;

    tokio::time::timeout(Duration::from_secs(2), supervisor.stop(id))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(supervisor.status(id).unwrap().state, ProcessState::Stopped,);
}
#[tokio::test]
async fn manages_multiple_plugins() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let first = "org.ucs.first";
    let p1 = create_plugin(root.path(), first, "never", 0);
    let p1_approval = PluginApproval::denied(&p1.manifest);

    let second = "org.ucs.second";
    let p2 = create_plugin(root.path(), second, "on-failure", 2);
    let p2_approval = PluginApproval::denied(&p2.manifest);

    supervisor.register(p1, p1_approval).unwrap();
    supervisor.register(p2, p2_approval).unwrap();

    supervisor.start(first).await.unwrap();
    supervisor.start(second).await.unwrap();

    let first_status = wait_for_state(&supervisor, first, ProcessState::Failed).await;

    let second_status = wait_for_state(&supervisor, second, ProcessState::Failed).await;

    assert_eq!(first_status.restart_attempts, 0);
    assert_eq!(second_status.restart_attempts, 2);

    supervisor.shutdown_all().await.unwrap();
}

#[tokio::test]
async fn unregisters_plugin() {
    let root = tempfile::tempdir().unwrap();

    let mut supervisor = supervisor(root.path());

    let id = "org.ucs.echo";
    let plugin = create_plugin(root.path(), id, "never", 0);
    let approval = PluginApproval::denied(&plugin.manifest);
    supervisor.register(plugin, approval).unwrap();

    supervisor.unregister(id).await.unwrap();

    assert!(supervisor.list().is_empty());

    assert!(matches!(
        supervisor.status(id),
        Err(RuntimeError::PluginNotRegistered)
    ));
}
