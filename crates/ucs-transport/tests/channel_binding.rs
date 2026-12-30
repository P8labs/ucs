use std::fs;

use rcgen::{CertifiedKey, generate_simple_self_signed};

use tempfile::TempDir;

use tokio::net::{TcpListener, TcpStream};

use ucs_transport::tls::{
    ChannelBinding, accept_tls, client_channel_binding, client_connector, connect_tls,
    server_acceptor, server_channel_binding,
};

struct TestCertificates {
    directory: TempDir,
}

impl TestCertificates {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();

        let CertifiedKey { cert, key_pair } =
            generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();

        fs::write(directory.path().join("cert.pem"), cert.pem()).unwrap();

        fs::write(directory.path().join("key.pem"), key_pair.serialize_pem()).unwrap();

        Self { directory }
    }
}

async fn establish_connection(certificates: &TestCertificates) -> (ChannelBinding, ChannelBinding) {
    let cert_path = certificates.directory.path().join("cert.pem");

    let key_path = certificates.directory.path().join("key.pem");

    let acceptor = server_acceptor(&cert_path, &key_path).unwrap();

    let connector = client_connector(&cert_path).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();

    let address = listener.local_addr().unwrap();

    let server = async move {
        let (stream, _) = listener.accept().await.unwrap();

        let stream = accept_tls(&acceptor, stream).await.unwrap();

        server_channel_binding(&stream).unwrap()
    };

    let client = async move {
        let stream = TcpStream::connect(address).await.unwrap();

        let stream = connect_tls(&connector, "localhost", stream).await.unwrap();

        client_channel_binding(&stream).unwrap()
    };

    tokio::join!(client, server)
}

#[tokio::test]
async fn client_and_server_bindings_match() {
    let certificates = TestCertificates::new();

    let (client, server) = establish_connection(&certificates).await;

    assert_eq!(client, server);
}

#[tokio::test]
async fn independent_connections_have_distinct_bindings() {
    let certificates = TestCertificates::new();

    let (first, first_server) = establish_connection(&certificates).await;

    let (second, second_server) = establish_connection(&certificates).await;

    assert_eq!(first, first_server);
    assert_eq!(second, second_server);

    assert_ne!(first, second);
}
