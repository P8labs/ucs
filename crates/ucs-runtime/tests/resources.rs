#![cfg(target_os = "linux")]

use uuid::Uuid;

use ucs_runtime::{
    RuntimeError,
    manifest::ResourceConfig,
    sandbox::{ResourceLimits, ResourceScope},
};

#[test]
fn converts_resource_limits() {
    let config = ResourceConfig {
        memory_mb: 128,
        cpu_percent: 50,
        max_processes: 16,
    };

    let limits = ResourceLimits::new(&config).unwrap();

    assert_eq!(limits.memory_bytes, 134_217_728,);

    assert_eq!(limits.cpu_percent, 50);

    assert_eq!(limits.max_tasks, 16);
}

#[test]
fn rejects_invalid_memory_limit() {
    let config = ResourceConfig {
        memory_mb: 0,
        ..Default::default()
    };

    assert!(matches!(
        ResourceLimits::new(&config),
        Err(RuntimeError::InvalidResourceLimits)
    ));
}

#[test]
fn rejects_invalid_cpu_limit() {
    let config = ResourceConfig {
        cpu_percent: 0,
        ..Default::default()
    };

    assert!(matches!(
        ResourceLimits::new(&config),
        Err(RuntimeError::InvalidResourceLimits)
    ));
}

#[test]
fn rejects_invalid_task_limit() {
    let config = ResourceConfig {
        max_processes: 0,
        ..Default::default()
    };

    assert!(matches!(
        ResourceLimits::new(&config),
        Err(RuntimeError::InvalidResourceLimits)
    ));
}

#[test]
fn generates_systemd_properties() {
    let limits = ResourceLimits::new(&ResourceConfig {
        memory_mb: 128,
        cpu_percent: 50,
        max_processes: 16,
    })
    .unwrap();

    assert_eq!(
        limits.properties(),
        vec![
            "MemoryMax=134217728",
            "CPUQuota=50%",
            "TasksMax=16",
            "MemorySwapMax=0",
        ],
    );
}

#[test]
#[ignore = "Requires systemd binaries"]
fn generates_unique_scope_names() {
    let first = ResourceScope::new(Uuid::new_v4()).unwrap();

    let second = ResourceScope::new(Uuid::new_v4()).unwrap();

    assert_ne!(first.unit(), second.unit(),);

    assert!(first.unit().starts_with("ucs-plugin-"));

    assert!(first.unit().ends_with(".scope"));
}

#[test]
#[ignore = "Requires systemd binaries"]
fn wraps_sandbox_command() {
    use tokio::process::Command;

    let scope = ResourceScope::new(Uuid::new_v4()).unwrap();

    let limits = ResourceLimits::new(&ResourceConfig::default()).unwrap();

    let mut sandbox = Command::new("/usr/bin/bwrap");

    sandbox.args(["--unshare-all", "--", "/bin/true"]);

    let command = scope.wrap(&sandbox, &limits);

    let args: Vec<_> = command
        .as_std()
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();

    assert!(args.contains(&"--user".into()));

    assert!(args.contains(&"--scope".into()));

    assert!(args.contains(&"/usr/bin/bwrap".into(),));

    assert!(args.contains(&"--unshare-all".into(),));
}

#[tokio::test]
#[ignore = "Requires systemd user manager and cgroups v2"]
async fn enforces_kernel_resource_limits() {
    use std::{process::Stdio, time::Duration};

    use tokio::process::Command;

    let scope = ResourceScope::new(Uuid::new_v4()).unwrap();

    let limits = ResourceLimits::new(&ResourceConfig {
        memory_mb: 128,
        cpu_percent: 50,
        max_processes: 16,
    })
    .unwrap();

    let mut probe = Command::new("/bin/sh");

    probe.args([
        "-c",
        r#"
set -eu

CGROUP=$(cut -d: -f3 /proc/self/cgroup)
BASE="/sys/fs/cgroup$CGROUP"

cat "$BASE/memory.max"
cat "$BASE/cpu.max"
cat "$BASE/pids.max"
cat "$BASE/memory.swap.max"
"#,
    ]);

    let mut command = scope.wrap(&probe, &limits);

    command.stdout(Stdio::piped()).stderr(Stdio::piped());

    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .unwrap()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr),
    );

    let stdout = String::from_utf8(output.stdout).unwrap();

    let lines: Vec<_> = stdout.lines().collect();

    assert_eq!(lines.len(), 4);

    assert_eq!(lines[0], "134217728");

    let cpu: Vec<u64> = lines[1]
        .split_whitespace()
        .map(|value| value.parse().unwrap())
        .collect();

    assert_eq!(cpu.len(), 2);

    assert_eq!(cpu[0] * 2, cpu[1]);

    assert_eq!(lines[2], "16");

    assert_eq!(lines[3], "0");
}

#[tokio::test]
#[ignore = "Requires systemd user manager"]
async fn stops_scope_and_descendants() {
    use std::{process::Stdio, time::Duration};

    use tokio::{
        io::{AsyncBufReadExt, BufReader},
        process::Command,
    };

    let scope = ResourceScope::new(Uuid::new_v4()).unwrap();

    let limits = ResourceLimits::new(&ResourceConfig::default()).unwrap();

    let mut probe = Command::new("/bin/sh");

    probe.args([
        "-c",
        r#"
sleep 60 &
echo $!
wait
"#,
    ]);

    let mut command = scope.wrap(&probe, &limits);

    command.stdout(Stdio::piped());

    let mut child = command.spawn().unwrap();

    let stdout = child.stdout.take().unwrap();

    let mut reader = BufReader::new(stdout);

    let mut line = String::new();

    tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();

    let descendant: u32 = line.trim().parse().unwrap();

    let path = format!("/proc/{descendant}");

    assert!(std::path::Path::new(&path).exists());

    scope.stop().await.unwrap();

    tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .unwrap()
        .unwrap();

    tokio::time::timeout(Duration::from_secs(5), async {
        while std::path::Path::new(&path).exists() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}
