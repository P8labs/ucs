#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

use tokio::sync::{mpsc, oneshot};

use tokio_stream::wrappers::ReceiverStream;

use tonic::{Request, Response, Status, Streaming, transport::Server};

use ucs_plugin_protocol::{API_VERSION, MAX_GRPC_MESSAGE_SIZE, v1::*};

use ucs_plugin_protocol::v1::{
    plugin_host_client::PluginHostClient,
    plugin_host_server::{PluginHost, PluginHostServer},
};

use ucs_runtime::transport::unix::{UnixSocket, connect};

use uuid::Uuid;

const TEST_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Default)]
struct TestHost;

#[tonic::async_trait]
impl PluginHost for TestHost {
    type OpenStreamStream = ReceiverStream<Result<HostEnvelope, Status>>;

    async fn open_stream(
        &self,
        request: Request<Streaming<PluginEnvelope>>,
    ) -> Result<Response<Self::OpenStreamStream>, Status> {
        let mut inbound = request.into_inner();

        let first = tokio::time::timeout(TEST_TIMEOUT, inbound.message())
            .await
            .map_err(|_| Status::deadline_exceeded("Hello timed out"))??
            .ok_or_else(|| Status::invalid_argument("Missing hello"))?;

        let Some(plugin_envelope::Payload::Hello(hello)) = first.payload else {
            return Err(Status::invalid_argument("Expected PluginHello"));
        };

        if !hello.supported_api_versions.contains(&API_VERSION) {
            return Err(Status::failed_precondition("Incompatible API version"));
        }

        let (tx, rx) = mpsc::channel(8);

        let correlation_id = Uuid::new_v4().to_string();

        let initialize = HostEnvelope {
            payload: Some(host_envelope::Payload::Command(HostCommand {
                correlation_id,

                command: Some(host_command::Command::Initialize(InitializeRequest {
                    api_version: API_VERSION,
                    instance_id: Uuid::new_v4().to_string(),
                    host_version: "0.1.0".into(),
                    data_directory: "/data".into(),
                })),
            })),
        };

        tx.send(Ok(initialize))
            .await
            .map_err(|_| Status::internal("Output channel closed"))?;

        // Keep both sides of the stream alive
        // until the plugin disconnects.
        tokio::spawn(async move {
            while let Ok(Some(_)) = inbound.message().await {}

            drop(tx);
        });

        Ok(Response::new(ReceiverStream::new(rx)))
    }
}

#[tokio::test]
async fn grpc_over_unix_socket() {
    let directory = tempfile::tempdir().unwrap();

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();

    let path = directory.path().join("plugin.sock");

    let (socket, incoming) = UnixSocket::bind(&path).unwrap();

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let server = tokio::spawn(async move {
        let _socket = socket;

        let service = PluginHostServer::new(TestHost)
            .max_decoding_message_size(MAX_GRPC_MESSAGE_SIZE)
            .max_encoding_message_size(MAX_GRPC_MESSAGE_SIZE);

        Server::builder()
            .add_service(service)
            .serve_with_incoming_shutdown(incoming, async {
                let _ = shutdown_rx.await;
            })
            .await
    });

    let channel = connect(&path).await.unwrap();

    let mut client = PluginHostClient::new(channel)
        .max_decoding_message_size(MAX_GRPC_MESSAGE_SIZE)
        .max_encoding_message_size(MAX_GRPC_MESSAGE_SIZE);

    let (tx, rx) = mpsc::channel::<PluginEnvelope>(8);

    let hello = PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Hello(PluginHello {
            info: Some(PluginInfo {
                id: "org.ucs.test".into(),
                name: "Test Plugin".into(),
                version: "0.1.0".into(),
                description: "Transport test".into(),
                implementation_language: "rust".into(),
            }),

            supported_api_versions: vec![API_VERSION],

            capabilities: vec![],
        })),
    };

    tx.send(hello).await.unwrap();

    let response = tokio::time::timeout(TEST_TIMEOUT, client.open_stream(ReceiverStream::new(rx)))
        .await
        .unwrap()
        .unwrap();

    let mut inbound = response.into_inner();

    let envelope = tokio::time::timeout(TEST_TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
        panic!("Expected host command");
    };

    let Some(host_command::Command::Initialize(init)) = command.command else {
        panic!("Expected initialize command");
    };

    assert_eq!(init.api_version, API_VERSION,);

    assert!(Uuid::parse_str(&command.correlation_id).is_ok());

    drop(tx);
    drop(inbound);
    drop(client);

    shutdown_tx.send(()).unwrap();

    tokio::time::timeout(TEST_TIMEOUT, server)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    assert!(!path.exists());
}

#[tokio::test]
async fn socket_has_private_permissions() {
    let directory = tempfile::tempdir().unwrap();

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();

    let path = directory.path().join("private.sock");

    let (socket, incoming) = UnixSocket::bind(&path).unwrap();

    let mode = fs::metadata(&path).unwrap().permissions().mode();

    assert_eq!(mode & 0o777, 0o600);

    drop(incoming);
    drop(socket);

    assert!(!path.exists());
}

#[tokio::test]
async fn existing_socket_is_not_overwritten() {
    let directory = tempfile::tempdir().unwrap();

    fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();

    let path = directory.path().join("existing.sock");

    let (_socket, _incoming) = UnixSocket::bind(&path).unwrap();

    let result = UnixSocket::bind(&path);

    assert!(matches!(
        result,
        Err(ucs_runtime::RuntimeError::SocketAlreadyExists)
    ));

    assert!(path.exists());
}
