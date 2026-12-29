#![cfg(target_os = "linux")]

use ucs_runtime::{
    RuntimeError,
    sandbox::{Bubblewrap, SandboxBackend},
};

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
