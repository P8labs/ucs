use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use tokio::sync::{mpsc, watch};

use tokio_stream::wrappers::ReceiverStream;

use tonic::{Request, Response, Status, Streaming};

use ucs_plugin_protocol::v1::{
    HostEnvelope, PluginEnvelope, plugin_envelope, plugin_host_server::PluginHost,
};

use super::{ConnectionConfig, ConnectionState, handshake::perform_handshake};

#[derive(Clone)]
pub struct PluginConnectionService {
    config: Arc<ConnectionConfig>,

    state: watch::Sender<ConnectionState>,

    connected: Arc<AtomicBool>,
}

impl PluginConnectionService {
    pub fn new(config: ConnectionConfig) -> Self {
        let (state, _) = watch::channel(ConnectionState::AwaitingHello);

        Self {
            config: Arc::new(config),

            state,

            connected: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn subscribe_state(&self) -> watch::Receiver<ConnectionState> {
        self.state.subscribe()
    }

    pub fn state(&self) -> ConnectionState {
        *self.state.borrow()
    }
}

struct ConnectionGuard {
    connected: Arc<AtomicBool>,

    state: watch::Sender<ConnectionState>,
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.state.send_replace(ConnectionState::Disconnected);

        self.connected.store(false, Ordering::Release);
    }
}

#[tonic::async_trait]
impl PluginHost for PluginConnectionService {
    type OpenStreamStream = ReceiverStream<Result<HostEnvelope, Status>>;

    async fn open_stream(
        &self,
        request: Request<Streaming<PluginEnvelope>>,
    ) -> Result<Response<Self::OpenStreamStream>, Status> {
        if self
            .connected
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(Status::already_exists("Plugin instance already connected"));
        }

        let guard = ConnectionGuard {
            connected: self.connected.clone(),

            state: self.state.clone(),
        };

        let mut inbound = request.into_inner();

        let (tx, rx) = mpsc::channel(self.config.channel_capacity.max(1));

        let config = self.config.clone();

        let state = self.state.clone();

        tokio::spawn(async move {
            let _guard = guard;

            let result = tokio::select! {
                _ = tx.closed() => return,

                result = perform_handshake(
                    &mut inbound,
                    &tx,
                    &config,
                    &state,
                ) => result,
            };

            let handshake = match result {
                Ok(result) => result,

                Err(error) => {
                    let _ = tx.send(Err(error)).await;
                    return;
                }
            };

            tracing::info!(
                plugin_id = %handshake.plugin.id,
                api_version = handshake.api_version,
                "Plugin connection ready",
            );

            loop {
                let message = tokio::select! {
                    _ = tx.closed() => break,

                    message = inbound.message() => message,
                };

                match message {
                    Ok(Some(envelope)) => {
                        match envelope.payload {
                            Some(plugin_envelope::Payload::Event(_)) => {
                                // Event routing will be
                                // implemented later.
                                tracing::debug!("Plugin event received",);
                            }

                            _ => {
                                let _ = tx
                                    .send(Err(Status::invalid_argument(
                                        "Unexpected plugin envelope",
                                    )))
                                    .await;

                                break;
                            }
                        }
                    }

                    Ok(None) => break,

                    Err(_) => break,
                }
            }

            tracing::info!(
                plugin_id = %config.expected_plugin_id,
                "Plugin disconnected",
            );
        });

        Ok(Response::new(ReceiverStream::new(rx)))
    }
}
