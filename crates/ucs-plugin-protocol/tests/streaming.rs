use prost::Message as ProstMessage;

use ucs_plugin_protocol::{API_VERSION, v1::*};

const CORRELATION_ID: &str = "550e8400-e29b-41d4-a716-446655440000";

fn roundtrip<T>(value: T) -> T
where
    T: ProstMessage + Default + PartialEq + std::fmt::Debug,
{
    let bytes = value.encode_to_vec();

    let decoded = T::decode(bytes.as_slice()).unwrap();

    assert_eq!(value, decoded);

    decoded
}

#[test]
fn plugin_hello_envelope_roundtrip() {
    let envelope = PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Hello(PluginHello {
            info: Some(PluginInfo {
                id: "org.ucs.echo".into(),
                name: "Echo".into(),
                version: "0.1.0".into(),
                description: "Test plugin".into(),
                implementation_language: "rust".into(),
            }),

            supported_api_versions: vec![API_VERSION],

            capabilities: vec![Capability::SendText as i32, Capability::ReceiveText as i32],
        })),
    };

    roundtrip(envelope);
}

#[test]
fn initialize_command_roundtrip() {
    let envelope = HostEnvelope {
        payload: Some(host_envelope::Payload::Command(HostCommand {
            correlation_id: CORRELATION_ID.into(),

            command: Some(host_command::Command::Initialize(InitializeRequest {
                api_version: API_VERSION,
                instance_id: "test-instance".into(),
                host_version: "0.1.0".into(),
                data_directory: "/data".into(),
            })),
        })),
    };

    roundtrip(envelope);
}

#[test]
fn initialize_response_roundtrip() {
    let envelope = PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Response(PluginResponse {
            correlation_id: CORRELATION_ID.into(),

            response: Some(plugin_response::Response::Initialize(InitializeResponse {
                accepted: true,
                error_message: String::new(),
            })),
        })),
    };

    roundtrip(envelope);
}

#[test]
fn plugin_ready_roundtrip() {
    roundtrip(PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Ready(PluginReady {})),
    });
}

#[test]
fn command_error_roundtrip() {
    roundtrip(PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Response(PluginResponse {
            correlation_id: CORRELATION_ID.into(),

            response: Some(plugin_response::Response::Error(CommandError {
                code: ErrorCode::RateLimited as i32,

                message: "Rate limited".into(),

                retry_after_ms: Some(5000),
            })),
        })),
    });
}

#[test]
fn account_event_roundtrip() {
    roundtrip(PluginEnvelope {
        payload: Some(plugin_envelope::Payload::Event(PluginEvent {
            event: Some(plugin_event::Event::AccountStatusChanged(
                AccountStatusChanged {
                    account_id: CORRELATION_ID.into(),

                    status: AccountStatus::Connected as i32,

                    reason: None,
                },
            )),
        })),
    });
}

#[test]
fn correlation_id_is_preserved() {
    let command = HostCommand {
        correlation_id: CORRELATION_ID.into(),

        command: Some(host_command::Command::Health(HealthRequest {})),
    };

    let decoded_command = roundtrip(command);

    let response = PluginResponse {
        correlation_id: decoded_command.correlation_id.clone(),

        response: Some(plugin_response::Response::Health(HealthResponse {
            healthy: true,
            uptime_seconds: 100,
            detail: String::new(),
        })),
    };

    let decoded_response = roundtrip(response);

    assert_eq!(
        decoded_command.correlation_id,
        decoded_response.correlation_id,
    );
}

#[test]
fn empty_envelope_is_representable() {
    let envelope = PluginEnvelope::default();

    let decoded = roundtrip(envelope);

    assert!(decoded.payload.is_none());
}
