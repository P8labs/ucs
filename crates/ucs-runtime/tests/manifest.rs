use ucs_models::Capability;

use ucs_runtime::{
    RuntimeError,
    manifest::{
        MAX_MANIFEST_SIZE, RestartPolicy, is_valid_entrypoint, is_valid_plugin_id, parse_manifest,
    },
};

const VALID_MANIFEST: &str = r#"
manifest_version = 1

[plugin]
id = "org.ucs.echo"
name = "Echo"
version = "0.1.0"
api_versions = [1]

[runtime]
type = "native"
entrypoint = "ucs-echo"

[capabilities]
provides = ["send_text", "receive_text"]
"#;

#[test]
fn parses_valid_manifest() {
    let manifest = parse_manifest(VALID_MANIFEST).unwrap();

    assert_eq!(manifest.plugin.id, "org.ucs.echo",);

    assert_eq!(manifest.plugin.version, "0.1.0",);

    assert!(
        manifest
            .capabilities
            .provides
            .contains(&Capability::SendText)
    );
}

#[test]
fn applies_secure_defaults() {
    let manifest = parse_manifest(VALID_MANIFEST).unwrap();

    assert!(!manifest.permissions.network);

    assert!(!manifest.permissions.persistent_storage);

    assert!(!manifest.permissions.host_filesystem);

    assert_eq!(manifest.resources.memory_mb, 128,);

    assert_eq!(manifest.restart.policy, RestartPolicy::OnFailure,);
}

#[test]
fn validates_plugin_ids() {
    assert!(is_valid_plugin_id("org.ucs.echo"));

    assert!(is_valid_plugin_id("com.example.my-plugin"));

    assert!(!is_valid_plugin_id("Echo"));

    assert!(!is_valid_plugin_id("org..echo"));

    assert!(!is_valid_plugin_id("../../echo"));

    assert!(!is_valid_plugin_id("org.ucs.echo-"));
}

#[test]
fn rejects_invalid_version() {
    let content = VALID_MANIFEST.replace("0.1.0", "invalid-version");

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::InvalidManifest(_))
    ));
}

#[test]
fn rejects_incompatible_api_version() {
    let content = VALID_MANIFEST.replace("api_versions = [1]", "api_versions = [999]");

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::InvalidManifest(_))
    ));
}

#[test]
fn validates_entrypoint_paths() {
    assert!(is_valid_entrypoint("ucs-echo"));

    assert!(is_valid_entrypoint("bin/ucs-echo"));

    assert!(!is_valid_entrypoint("/usr/bin/bash"));

    assert!(!is_valid_entrypoint("../../echo"));

    assert!(!is_valid_entrypoint("bin/../echo"));
}

#[test]
fn rejects_duplicate_capabilities() {
    let content = VALID_MANIFEST.replace(
        "\"send_text\", \"receive_text\"",
        "\"send_text\", \"send_text\"",
    );

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::InvalidManifest(_))
    ));
}

#[test]
fn rejects_invalid_resource_limits() {
    let content = format!(
        "{VALID_MANIFEST}\n\
         [resources]\n\
         memory_mb = 0\n"
    );

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::InvalidManifest(_))
    ));
}

#[test]
fn rejects_unknown_fields() {
    let content = format!(
        "{VALID_MANIFEST}\n\
         [permissions]\n\
         unknown_permission = true\n"
    );

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::ManifestParse(_))
    ));
}

#[test]
fn rejects_oversized_manifest() {
    let content = " ".repeat(MAX_MANIFEST_SIZE + 1);

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::InvalidManifest(_))
    ));
}

#[test]
fn rejects_host_filesystem_access() {
    let content = format!(
        "{VALID_MANIFEST}\n\
         [permissions]\n\
         host_filesystem = true\n"
    );

    assert!(matches!(
        parse_manifest(&content),
        Err(RuntimeError::InvalidManifest(_))
    ));
}

#[cfg(unix)]
#[test]
fn loads_valid_plugin_directory() {
    use std::{fs, os::unix::fs::PermissionsExt};

    use ucs_runtime::manifest::load_plugin;

    let directory = tempfile::tempdir().unwrap();

    fs::write(directory.path().join("plugin.toml"), VALID_MANIFEST).unwrap();

    let executable = directory.path().join("ucs-echo");

    fs::write(&executable, "#!/bin/sh\nexit 0\n").unwrap();

    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();

    let plugin = load_plugin(directory.path()).unwrap();

    assert_eq!(plugin.manifest.plugin.id, "org.ucs.echo",);

    assert_eq!(plugin.entrypoint, fs::canonicalize(executable).unwrap(),);
}

#[cfg(unix)]
#[test]
fn rejects_non_executable_entrypoint() {
    use std::{fs, os::unix::fs::PermissionsExt};

    use ucs_runtime::manifest::load_plugin;

    let directory = tempfile::tempdir().unwrap();

    fs::write(directory.path().join("plugin.toml"), VALID_MANIFEST).unwrap();

    let executable = directory.path().join("ucs-echo");

    fs::write(&executable, "not executable").unwrap();

    fs::set_permissions(&executable, fs::Permissions::from_mode(0o600)).unwrap();

    assert!(matches!(
        load_plugin(directory.path()),
        Err(RuntimeError::InvalidEntrypoint)
    ));
}

#[cfg(unix)]
#[test]
fn rejects_entrypoint_symlink_escape() {
    use std::{fs, os::unix::fs::symlink};

    use ucs_runtime::manifest::load_plugin;

    let directory = tempfile::tempdir().unwrap();

    let external = tempfile::NamedTempFile::new().unwrap();

    fs::write(directory.path().join("plugin.toml"), VALID_MANIFEST).unwrap();

    symlink(external.path(), directory.path().join("ucs-echo")).unwrap();

    assert!(matches!(
        load_plugin(directory.path()),
        Err(RuntimeError::InvalidEntrypoint)
    ));
}
