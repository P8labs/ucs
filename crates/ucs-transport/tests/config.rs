use std::fs;

use tempfile::tempdir;

use ucs_transport::{
    TransportError,
    tls::{client_config, server_config},
};

#[test]
fn rejects_missing_ca_file() {
    let directory = tempdir().unwrap();

    let path = directory.path().join("missing.crt");

    assert!(matches!(client_config(path), Err(TransportError::Io(_))));
}

#[test]
fn rejects_empty_ca_file() {
    let directory = tempdir().unwrap();

    let path = directory.path().join("empty.crt");

    fs::write(&path, b"").unwrap();

    assert!(matches!(
        client_config(path),
        Err(TransportError::MissingCertificates)
    ));
}

#[test]
fn rejects_missing_server_certificate() {
    let directory = tempdir().unwrap();

    let certificate = directory.path().join("relay.crt");

    let key = directory.path().join("relay.key");

    assert!(matches!(
        server_config(certificate, key),
        Err(TransportError::Io(_))
    ));
}

#[test]
fn rejects_empty_server_certificate() {
    let directory = tempdir().unwrap();

    let certificate = directory.path().join("relay.crt");

    let key = directory.path().join("relay.key");

    fs::write(&certificate, b"").unwrap();

    assert!(matches!(
        server_config(certificate, key),
        Err(TransportError::MissingCertificates)
    ));
}
