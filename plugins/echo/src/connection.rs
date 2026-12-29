use std::{path::Path, time::Duration};

use anyhow::{Context, Result, bail, ensure};

use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

use tonic::{Request, Streaming};

use ucs_plugin_protocol::{
    API_VERSION, MAX_GRPC_MESSAGE_SIZE, SUPPORTED_API_VERSIONS,
    v1::{
        Capability, HostEnvelope, InitializeResponse, PluginEnvelope, PluginHello, PluginInfo,
        PluginReady, PluginResponse, host_command::Command, host_envelope, plugin_envelope,
        plugin_host_client::PluginHostClient, plugin_response::Response,
    },
};

use ucs_runtime::transport::unix;

use crate::{config::Config, handler::Handler};

const CHANNEL_CAPACITY: usize = 32;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Connection {
    outbound: mpsc::Sender<PluginEnvelope>,
    inbound: Streaming<HostEnvelope>,
}

impl Connection {
    pub async fn connect(config: &Config) -> Result<Self> {
        let channel = unix::connect(&config.socket_path)
            .await
            .context("Failed to connect to UCS socket")?;

        let mut client = PluginHostClient::new(channel)
            .max_decoding_message_size(MAX_GRPC_MESSAGE_SIZE)
            .max_encoding_message_size(MAX_GRPC_MESSAGE_SIZE);

        let (outbound, receiver) = mpsc::channel(CHANNEL_CAPACITY);

        let mut request = Request::new(ReceiverStream::new(receiver));

        config.auth.attach(request.metadata_mut())?;

        let response = tokio::time::timeout(HANDSHAKE_TIMEOUT, client.open_stream(request))
            .await
            .context("IPC stream opening timed out")??;

        Ok(Self {
            outbound,
            inbound: response.into_inner(),
        })
    }

    async fn send(&self, payload: plugin_envelope::Payload) -> Result<()> {
        self.outbound
            .send(PluginEnvelope {
                payload: Some(payload),
            })
            .await
            .context("UCS outbound stream closed")
    }

    async fn send_hello(&self, config: &Config) -> Result<()> {
        self.send(plugin_envelope::Payload::Hello(PluginHello {
            info: Some(PluginInfo {
                id: config.plugin_id.clone(),

                name: "Echo".into(),

                version: env!("CARGO_PKG_VERSION").into(),

                description: "UCS reference plugin".into(),

                implementation_language: "rust".into(),
            }),

            supported_api_versions: SUPPORTED_API_VERSIONS.to_vec(),

            capabilities: vec![
                Capability::SendText as i32,
                Capability::ReceiveText as i32,
                Capability::ListConversations as i32,
            ],
        }))
        .await
    }

    pub async fn handshake(&mut self, config: &Config) -> Result<()> {
        tokio::time::timeout(HANDSHAKE_TIMEOUT, self.perform_handshake(config))
            .await
            .context("Plugin handshake timed out")?
    }

    async fn perform_handshake(&mut self, config: &Config) -> Result<()> {
        self.send_hello(config).await?;

        let envelope = self
            .inbound
            .message()
            .await?
            .context("Host disconnected during initialization")?;

        let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
            bail!("Expected initialization command");
        };

        let Some(Command::Initialize(initialize)) = command.command else {
            bail!("Expected InitializeRequest");
        };

        ensure!(
            initialize.api_version == API_VERSION,
            "Unsupported negotiated API version"
        );

        ensure!(
            initialize.instance_id == config.instance_id.to_string(),
            "Initialization instance mismatch"
        );

        ensure!(
            Path::new(&initialize.data_directory) == config.data_directory.as_path(),
            "Initialization data directory mismatch"
        );

        ensure!(
            initialize.host_version == config.host_version,
            "Host version mismatch"
        );

        self.send(plugin_envelope::Payload::Response(PluginResponse {
            correlation_id: command.correlation_id,

            response: Some(Response::Initialize(InitializeResponse {
                accepted: true,

                error_message: String::new(),
            })),
        }))
        .await?;

        self.send(plugin_envelope::Payload::Ready(PluginReady {}))
            .await?;

        Ok(())
    }

    pub async fn run(mut self, mut handler: Handler) -> Result<()> {
        while let Some(envelope) = self.inbound.message().await? {
            let Some(host_envelope::Payload::Command(command)) = envelope.payload else {
                bail!("Invalid host envelope");
            };

            let result = handler.handle(command);

            self.send(plugin_envelope::Payload::Response(result.response))
                .await?;

            for event in result.events {
                self.send(plugin_envelope::Payload::Event(event)).await?;
            }

            if result.shutdown {
                // Close our outgoing stream after queuing
                // the shutdown acknowledgement.
                drop(self.outbound);

                // Allow the transport to flush the response
                // before the process exits.
                tokio::time::timeout(Duration::from_secs(2), async {
                    while self.inbound.message().await?.is_some() {}

                    Ok::<(), tonic::Status>(())
                })
                .await
                .ok()
                .transpose()?;

                return Ok(());
            }
        }

        bail!("UCS host disconnected unexpectedly");
    }
}
