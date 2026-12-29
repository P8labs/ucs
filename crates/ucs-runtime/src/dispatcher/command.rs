use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::sync::{Semaphore, TryAcquireError, mpsc, oneshot};

use tonic::Status;

use uuid::Uuid;

use ucs_plugin_protocol::v1::{
    HostCommand, HostEnvelope, PluginResponse, host_command::Command, host_envelope,
    plugin_response::Response,
};

use crate::{RuntimeError, RuntimeResult};

use super::{
    CommandKind,
    pending::{PendingGuard, PendingRegistry, PendingRequest},
};

#[derive(Clone)]
pub struct CommandDispatcher {
    outbound: mpsc::Sender<Result<HostEnvelope, Status>>,

    pending: PendingRegistry,

    capacity: Arc<Semaphore>,

    timeout: Duration,
}

impl CommandDispatcher {
    pub fn new(
        outbound: mpsc::Sender<Result<HostEnvelope, Status>>,

        max_pending: usize,

        timeout: Duration,
    ) -> Self {
        Self {
            outbound,

            pending: Arc::new(Mutex::new(HashMap::new())),

            capacity: Arc::new(Semaphore::new(max_pending.max(1))),

            timeout,
        }
    }

    pub fn pending_count(&self) -> usize {
        self.pending
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .len()
    }
}

impl CommandDispatcher {
    pub async fn send_command(&self, command: Command) -> RuntimeResult<Response> {
        let kind = CommandKind::from_command(&command);

        if kind == CommandKind::Initialize {
            return Err(RuntimeError::ReservedCommand);
        }

        let permit = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|error| match error {
                TryAcquireError::Closed => RuntimeError::Disconnected,

                TryAcquireError::NoPermits => RuntimeError::TooManyPendingCommands,
            })?;

        let correlation_id = Uuid::new_v4();

        let (response_tx, response_rx) = oneshot::channel();

        {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner());

            if self.capacity.is_closed() {
                return Err(RuntimeError::Disconnected);
            }

            pending.insert(
                correlation_id,
                PendingRequest {
                    kind,
                    sender: response_tx,
                },
            );
        }

        let _guard = PendingGuard {
            id: correlation_id,
            registry: self.pending.clone(),
        };

        let _permit = permit;

        let envelope = HostEnvelope {
            payload: Some(host_envelope::Payload::Command(HostCommand {
                correlation_id: correlation_id.to_string(),

                command: Some(command),
            })),
        };

        let operation = async {
            self.outbound
                .send(Ok(envelope))
                .await
                .map_err(|_| RuntimeError::Disconnected)?;

            response_rx.await.map_err(|_| RuntimeError::Disconnected)?
        };

        tokio::time::timeout(self.timeout, operation)
            .await
            .map_err(|_| RuntimeError::CommandTimeout)?
    }
}

impl CommandDispatcher {
    pub fn handle_response(&self, response: PluginResponse) -> RuntimeResult<bool> {
        let correlation_id = Uuid::parse_str(&response.correlation_id)
            .map_err(|_| RuntimeError::Protocol("Invalid correlation ID".into()))?;

        let request = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&correlation_id);

        let Some(request) = request else {
            // Late, duplicate or unknown response.
            return Ok(false);
        };

        let Some(payload) = response.response else {
            let _ = request.sender.send(Err(RuntimeError::UnexpectedResponse));

            return Err(RuntimeError::UnexpectedResponse);
        };

        if !request.kind.matches_response(&payload) {
            let _ = request.sender.send(Err(RuntimeError::UnexpectedResponse));

            return Err(RuntimeError::UnexpectedResponse);
        }

        let result = match payload {
            Response::Error(error) => Err(RuntimeError::CommandRejected {
                code: error.code,
                message: error
                    .message
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(512)
                    .collect(),
            }),

            response => Ok(response),
        };

        let _ = request.sender.send(result);

        Ok(true)
    }
}

impl CommandDispatcher {
    pub fn disconnect(&self) {
        self.capacity.close();

        let requests = {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner());

            std::mem::take(&mut *pending)
        };

        for (_, request) in requests {
            let _ = request.sender.send(Err(RuntimeError::Disconnected));
        }
    }
}
