use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::sync::oneshot;

use uuid::Uuid;

use ucs_plugin_protocol::v1::plugin_response::Response;

use crate::RuntimeResult;

use super::CommandKind;

pub(crate) struct PendingRequest {
    pub kind: CommandKind,

    pub sender: oneshot::Sender<RuntimeResult<Response>>,
}

pub(crate) type PendingRegistry = Arc<Mutex<HashMap<Uuid, PendingRequest>>>;

pub(crate) struct PendingGuard {
    pub id: Uuid,

    pub registry: PendingRegistry,
}

impl Drop for PendingGuard {
    fn drop(&mut self) {
        self.registry
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&self.id);
    }
}
