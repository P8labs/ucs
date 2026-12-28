use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use tokio::sync::{mpsc, watch};

use tokio_stream::wrappers::ReceiverStream;

use tonic::{Request, Response, Status, Streaming};

use ucs_plugin_protocol::v1::{
    HostEnvelope, PluginEnvelope, host_command::Command, plugin_envelope,
    plugin_host_server::PluginHost, plugin_response::Response as CommandResponse,
};

use crate::{RuntimeError, RuntimeResult, dispatcher::CommandDispatcher, security::InstanceAuth};

use super::{ConnectionConfig, ConnectionState, handshake::perform_handshake};

#[derive(Clone)]
pub struct PluginConnectionService {
    config: Arc<ConnectionConfig>,
    auth: Arc<InstanceAuth>,
    state: watch::Sender<ConnectionState>,
    dispatcher: Arc<Mutex<Option<CommandDispatcher>>>,

    connected: Arc<AtomicBool>,
}

impl PluginConnectionService {
    pub fn new(config: ConnectionConfig, auth: InstanceAuth) -> Self {
        let (state, _) = watch::channel(ConnectionState::AwaitingHello);

        Self {
            config: Arc::new(config),
            auth: Arc::new(auth),
            dispatcher: Arc::new(Mutex::new(None)),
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

impl PluginConnectionService {
    pub async fn send_command(&self, command: Command) -> RuntimeResult<CommandResponse> {
        let dispatcher = {
            let slot = self
                .dispatcher
                .lock()
                .unwrap_or_else(|error| error.into_inner());

            if self.state() != ConnectionState::Ready {
                return Err(RuntimeError::NotReady);
            }

            slot.clone().ok_or(RuntimeError::NotReady)?
        };

        dispatcher.send_command(command).await
    }
}

struct ConnectionGuard {
    connected: Arc<AtomicBool>,

    state: watch::Sender<ConnectionState>,

    dispatcher: Arc<Mutex<Option<CommandDispatcher>>>,
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        let dispatcher = self
            .dispatcher
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();

        if let Some(dispatcher) = dispatcher {
            dispatcher.disconnect();
        }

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
        self.auth.verify(request.metadata())?;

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

            dispatcher: self.dispatcher.clone(),
        };

        let mut inbound = request.into_inner();

        let (tx, rx) = mpsc::channel(self.config.channel_capacity.max(1));

        let config = self.config.clone();

        let state = self.state.clone();
        let dispatcher_slot = self.dispatcher.clone();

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

            let dispatcher = CommandDispatcher::new(
                tx.clone(),
                config.max_pending_commands,
                config.command_timeout,
            );

            {
                let mut slot = dispatcher_slot
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());

                *slot = Some(dispatcher.clone());
            }

            state.send_replace(ConnectionState::Ready);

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
                            Some(plugin_envelope::Payload::Response(response)) => {
                                match dispatcher.handle_response(response) {
                                    Ok(true) => {}

                                    Ok(false) => {
                                        tracing::debug!("Ignoring unmatched plugin response",);
                                    }

                                    Err(_) => {
                                        let _ = tx
                                            .send(Err(Status::invalid_argument(
                                                "Invalid command response",
                                            )))
                                            .await;

                                        break;
                                    }
                                }
                            }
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
