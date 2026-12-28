use tokio::sync::{mpsc, watch};

use tonic::{Status, Streaming};

use uuid::Uuid;

use ucs_plugin_protocol::{SUPPORTED_API_VERSIONS, negotiate_api_version, v1::*};

use super::{ConnectionConfig, ConnectionState};

#[derive(Debug, Clone)]
pub struct HandshakeResult {
    pub plugin: PluginInfo,

    pub api_version: u32,

    pub capabilities: Vec<Capability>,
}

async fn receive_hello(inbound: &mut Streaming<PluginEnvelope>) -> Result<PluginHello, Status> {
    let envelope = inbound
        .message()
        .await?
        .ok_or_else(|| Status::unavailable("Plugin disconnected before hello"))?;

    match envelope.payload {
        Some(plugin_envelope::Payload::Hello(hello)) => Ok(hello),

        _ => Err(Status::invalid_argument("Expected PluginHello")),
    }
}

fn validate_hello(
    hello: &PluginHello,
    config: &ConnectionConfig,
) -> Result<HandshakeResult, Status> {
    let plugin = hello
        .info
        .clone()
        .ok_or_else(|| Status::invalid_argument("Missing plugin information"))?;

    if plugin.id != config.expected_plugin_id {
        return Err(Status::permission_denied("Unexpected plugin ID"));
    }

    if plugin.name.trim().is_empty() || plugin.version.trim().is_empty() {
        return Err(Status::invalid_argument("Invalid plugin metadata"));
    }

    let api_version = negotiate_api_version(SUPPORTED_API_VERSIONS, &hello.supported_api_versions)
        .ok_or_else(|| Status::failed_precondition("No compatible plugin API version"))?;

    let mut capabilities = Vec::new();

    for value in &hello.capabilities {
        let capability = Capability::try_from(*value)
            .map_err(|_| Status::invalid_argument("Unknown capability"))?;

        if capability == Capability::Unspecified {
            return Err(Status::invalid_argument("Unspecified capability"));
        }

        if !capabilities.contains(&capability) {
            capabilities.push(capability);
        }
    }

    Ok(HandshakeResult {
        plugin,
        api_version,
        capabilities,
    })
}

async fn send_initialize(
    outbound: &mpsc::Sender<Result<HostEnvelope, Status>>,
    config: &ConnectionConfig,
    api_version: u32,
) -> Result<String, Status> {
    let correlation_id = Uuid::new_v4().to_string();

    let envelope = HostEnvelope {
        payload: Some(host_envelope::Payload::Command(HostCommand {
            correlation_id: correlation_id.clone(),

            command: Some(host_command::Command::Initialize(InitializeRequest {
                api_version,

                instance_id: config.instance_id.to_string(),

                host_version: config.host_version.clone(),

                data_directory: config.data_directory.clone(),
            })),
        })),
    };

    outbound
        .send(Ok(envelope))
        .await
        .map_err(|_| Status::unavailable("Plugin output stream closed"))?;

    Ok(correlation_id)
}

async fn receive_initialize_response(
    inbound: &mut Streaming<PluginEnvelope>,
    expected_correlation_id: &str,
) -> Result<(), Status> {
    let envelope = inbound
        .message()
        .await?
        .ok_or_else(|| Status::unavailable("Plugin disconnected during initialization"))?;

    let Some(plugin_envelope::Payload::Response(response)) = envelope.payload else {
        return Err(Status::invalid_argument("Expected initialization response"));
    };

    if response.correlation_id != expected_correlation_id {
        return Err(Status::invalid_argument(
            "Invalid initialization correlation ID",
        ));
    }

    match response.response {
        Some(plugin_response::Response::Initialize(result)) if result.accepted => Ok(()),

        Some(plugin_response::Response::Initialize(_)) => Err(Status::failed_precondition(
            "Plugin rejected initialization",
        )),

        Some(plugin_response::Response::Error(_)) => {
            Err(Status::failed_precondition("Plugin initialization failed"))
        }

        _ => Err(Status::invalid_argument(
            "Unexpected initialization response",
        )),
    }
}

async fn receive_ready(inbound: &mut Streaming<PluginEnvelope>) -> Result<(), Status> {
    let envelope = inbound
        .message()
        .await?
        .ok_or_else(|| Status::unavailable("Plugin disconnected before readiness"))?;

    match envelope.payload {
        Some(plugin_envelope::Payload::Ready(_)) => Ok(()),

        _ => Err(Status::invalid_argument("Expected PluginReady")),
    }
}

pub async fn perform_handshake(
    inbound: &mut Streaming<PluginEnvelope>,

    outbound: &mpsc::Sender<Result<HostEnvelope, Status>>,

    config: &ConnectionConfig,

    state: &watch::Sender<ConnectionState>,
) -> Result<HandshakeResult, Status> {
    let handshake = async {
        state.send_replace(ConnectionState::AwaitingHello);

        let hello = receive_hello(inbound).await?;

        let result = validate_hello(&hello, config)?;

        state.send_replace(ConnectionState::Initializing);

        let correlation_id = send_initialize(outbound, config, result.api_version).await?;

        receive_initialize_response(inbound, &correlation_id).await?;

        state.send_replace(ConnectionState::AwaitingReady);

        receive_ready(inbound).await?;

        state.send_replace(ConnectionState::Ready);

        Ok(result)
    };

    tokio::time::timeout(config.handshake_timeout, handshake)
        .await
        .map_err(|_| Status::deadline_exceeded("Plugin handshake timed out"))?
}
