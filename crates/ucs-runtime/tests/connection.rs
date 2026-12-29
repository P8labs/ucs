#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

use tokio::sync::{mpsc, oneshot};

use tokio_stream::wrappers::ReceiverStream;

use tonic::{Code, transport::Server};

use ucs_plugin_protocol::{API_VERSION, MAX_GRPC_MESSAGE_SIZE, v1::*};

use ucs_plugin_protocol::v1::{
    plugin_host_client::PluginHostClient, plugin_host_server::PluginHostServer,
};

use ucs_models::Capability as ModelCapability;
use ucs_runtime::events::EventBus;
use ucs_runtime::manifest::parse_manifest;
use ucs_runtime::security::{AuthorizationPolicy, InstanceAuth, InstanceToken, PluginApproval};
use ucs_runtime::{
    connection::{ConnectionConfig, ConnectionState, PluginConnectionService},
    transport::unix::{UnixSocket, connect},
};

const TIMEOUT: Duration = Duration::from_secs(5);

struct TestHost {
    _directory: tempfile::TempDir,
    auth: InstanceAuth,
    service: PluginConnectionService,

    client: PluginHostClient<tonic::transport::Channel>,

    shutdown: oneshot::Sender<()>,

    server: tokio::task::JoinHandle<Result<(), tonic::transport::Error>>,
}

impl TestHost {
    async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();

        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();

        let path = directory.path().join("plugin.sock");

        let (socket, incoming) = UnixSocket::bind(&path).unwrap();

        let mut config = ConnectionConfig::new("org.ucs.echo", "/data");

        config.handshake_timeout = Duration::from_secs(1);
        let manifest = parse_manifest(
            r#"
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
"#,
        )
        .unwrap();

        let mut approval = PluginApproval::denied(&manifest);

        approval
            .capabilities
            .extend([ModelCapability::SendText, ModelCapability::ReceiveText]);

        let policy = AuthorizationPolicy::new(&manifest, &approval).unwrap();

        let auth = InstanceAuth::new(config.instance_id, InstanceToken::generate().unwrap());

        let service =
            PluginConnectionService::new(config, auth.clone(), policy, EventBus::default());
        let grpc_service = PluginHostServer::new(service.clone())
            .max_decoding_message_size(MAX_GRPC_MESSAGE_SIZE)
            .max_encoding_message_size(MAX_GRPC_MESSAGE_SIZE);

        let (shutdown, shutdown_rx) = oneshot::channel();

        let server = tokio::spawn(async move {
            let _socket = socket;

            Server::builder()
                .add_service(grpc_service)
                .serve_with_incoming_shutdown(incoming, async {
                    let _ = shutdown_rx.await;
                })
                .await
        });

        let channel = connect(&path).await.unwrap();

        let client = PluginHostClient::new(channel)
            .max_decoding_message_size(MAX_GRPC_MESSAGE_SIZE)
            .max_encoding_message_size(MAX_GRPC_MESSAGE_SIZE);

        Self {
            _directory: directory,
            service,
            client,
            shutdown,
            server,
            auth,
        }
    }

    async fn stop(self) {
        drop(self.client);

        let _ = self.shutdown.send(());

        tokio::time::timeout(TIMEOUT, self.server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }

    fn authenticated_request<T>(&self, stream: T) -> tonic::Request<T> {
        let mut request = tonic::Request::new(stream);

        self.auth.attach(request.metadata_mut()).unwrap();

        request
    }
}

fn hello(plugin_id: &str, versions: Vec<u32>) -> PluginEnvelope {
    PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Hello(PluginHello {
            info: Some(PluginInfo {
                id: plugin_id.into(),

                name: "Echo".into(),

                version: "0.1.0".into(),

                description: "Test plugin".into(),

                implementation_language: "rust".into(),
            }),

            supported_api_versions: versions,

            capabilities: vec![Capability::SendText as i32, Capability::ReceiveText as i32],
        })),
    }
}

fn initialize_response(correlation_id: String) -> PluginEnvelope {
    PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Response(PluginResponse {
            correlation_id,

            response: Some(plugin_response::Response::Initialize(InitializeResponse {
                accepted: true,

                error_message: String::new(),
            })),
        })),
    }
}

fn ready() -> PluginEnvelope {
    PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Ready(PluginReady {})),
    }
}

async fn wait_for_state(service: &PluginConnectionService, expected: ConnectionState) {
    let mut state = service.subscribe_state();

    tokio::time::timeout(TIMEOUT, state.wait_for(|current| *current == expected))
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn successful_plugin_handshake() {
    let mut host = TestHost::start().await;

    let (tx, rx) = mpsc::channel(8);

    tx.send(hello("org.ucs.echo", vec![API_VERSION]))
        .await
        .unwrap();

    let request = host.authenticated_request(ReceiverStream::new(rx));
    let mut inbound = host.client.open_stream(request).await.unwrap().into_inner();

    let envelope = tokio::time::timeout(TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
        panic!("Expected initialization command");
    };

    let Some(host_command::Command::Initialize(init)) = command.command else {
        panic!("Expected InitializeRequest");
    };

    assert_eq!(init.api_version, API_VERSION,);

    tx.send(initialize_response(command.correlation_id))
        .await
        .unwrap();

    tx.send(ready()).await.unwrap();

    wait_for_state(&host.service, ConnectionState::Ready).await;
    let service = host.service.clone();

    let health_task = tokio::spawn(async move {
        service
            .send_command(host_command::Command::Health(HealthRequest {}))
            .await
    });

    let envelope = tokio::time::timeout(TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
        panic!("Expected health command");
    };

    assert!(matches!(
        command.command,
        Some(host_command::Command::Health(_))
    ));

    tx.send(PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Response(PluginResponse {
            correlation_id: command.correlation_id,

            response: Some(plugin_response::Response::Health(HealthResponse {
                healthy: true,
                uptime_seconds: 42,
                detail: String::new(),
            })),
        })),
    })
    .await
    .unwrap();

    let response = tokio::time::timeout(TIMEOUT, health_task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let plugin_response::Response::Health(health) = response else {
        panic!("Expected health response");
    };

    assert!(health.healthy);

    assert_eq!(health.uptime_seconds, 42);

    drop(tx);
    drop(inbound);

    wait_for_state(&host.service, ConnectionState::Disconnected).await;

    host.stop().await;
}

#[tokio::test]
async fn rejects_unexpected_plugin_id() {
    let mut host = TestHost::start().await;

    let (tx, rx) = mpsc::channel(8);

    tx.send(hello("org.ucs.other", vec![API_VERSION]))
        .await
        .unwrap();

    let request = host.authenticated_request(ReceiverStream::new(rx));
    let mut inbound = host.client.open_stream(request).await.unwrap().into_inner();

    let error = tokio::time::timeout(TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap_err();

    assert_eq!(error.code(), Code::PermissionDenied,);

    drop(tx);
    drop(inbound);

    host.stop().await;
}

#[tokio::test]
async fn rejects_incompatible_api_version() {
    let mut host = TestHost::start().await;

    let (tx, rx) = mpsc::channel(8);

    tx.send(hello("org.ucs.echo", vec![999])).await.unwrap();

    let request = host.authenticated_request(ReceiverStream::new(rx));
    let mut inbound = host.client.open_stream(request).await.unwrap().into_inner();

    let error = tokio::time::timeout(TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap_err();

    assert_eq!(error.code(), Code::FailedPrecondition,);

    drop(tx);
    drop(inbound);

    host.stop().await;
}

#[tokio::test]
async fn rejects_ready_before_hello() {
    let mut host = TestHost::start().await;

    let (tx, rx) = mpsc::channel(8);

    tx.send(ready()).await.unwrap();

    let request = host.authenticated_request(ReceiverStream::new(rx));
    let mut inbound = host.client.open_stream(request).await.unwrap().into_inner();

    let error = tokio::time::timeout(TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap_err();

    assert_eq!(error.code(), Code::InvalidArgument,);

    drop(tx);
    drop(inbound);

    host.stop().await;
}

#[tokio::test]
async fn rejects_unauthenticated_connection() {
    let mut host = TestHost::start().await;

    let (_tx, rx) = mpsc::channel::<PluginEnvelope>(8);

    let result = tokio::time::timeout(TIMEOUT, host.client.open_stream(ReceiverStream::new(rx)))
        .await
        .unwrap();

    match result {
        Err(error) => {
            assert_eq!(error.code(), Code::Unauthenticated,);
        }

        Ok(_) => {
            panic!("Unauthenticated connection accepted");
        }
    }

    assert_eq!(host.service.state(), ConnectionState::AwaitingHello,);

    host.stop().await;
}

#[tokio::test]
async fn unauthorized_request_does_not_reserve_slot() {
    let mut host = TestHost::start().await;

    let (_invalid_tx, invalid_rx) = mpsc::channel::<PluginEnvelope>(8);

    let result = tokio::time::timeout(
        TIMEOUT,
        host.client.open_stream(ReceiverStream::new(invalid_rx)),
    )
    .await
    .unwrap();

    assert!(matches!(
        result,

        Err(error)
            if error.code()
                == Code::Unauthenticated
    ));

    let (tx, rx) = mpsc::channel(8);

    tx.send(hello("org.ucs.echo", vec![API_VERSION]))
        .await
        .unwrap();

    let request = host.authenticated_request(ReceiverStream::new(rx));

    let mut inbound = tokio::time::timeout(TIMEOUT, host.client.open_stream(request))
        .await
        .unwrap()
        .unwrap()
        .into_inner();

    let envelope = tokio::time::timeout(TIMEOUT, inbound.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
        panic!("Expected initialize command");
    };

    tx.send(initialize_response(command.correlation_id))
        .await
        .unwrap();

    tx.send(ready()).await.unwrap();

    wait_for_state(&host.service, ConnectionState::Ready).await;

    drop(tx);
    drop(inbound);

    wait_for_state(&host.service, ConnectionState::Disconnected).await;

    host.stop().await;
}
