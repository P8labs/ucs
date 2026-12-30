use std::{collections::HashMap, sync::Arc};

use tokio::sync::{Mutex, mpsc};
use ucs_protocol::RelayPacket;
use uuid::Uuid;

pub type PacketSender = mpsc::Sender<RelayPacket>;
pub type SharedState = Arc<Mutex<RelayState>>;

pub struct Client {
    pub id: Uuid,
    pub sender: PacketSender,
    pub public_key: [u8; 32],
}

pub struct ConnectionRequest {
    pub from: String,
    pub to: String,
}

pub struct Session {
    pub initiator: String,
    pub responder: String,
}

impl Session {
    pub fn peer(&self, address: &str) -> Option<&str> {
        if self.initiator == address {
            Some(&self.responder)
        } else if self.responder == address {
            Some(&self.initiator)
        } else {
            None
        }
    }

    pub fn contains(&self, address: &str) -> bool {
        self.peer(address).is_some()
    }
}

#[derive(Default)]
pub struct RelayState {
    pub clients: HashMap<String, Client>,
    pub requests: HashMap<Uuid, ConnectionRequest>,
    pub sessions: HashMap<Uuid, Session>,
}

impl RelayState {
    pub fn shared() -> SharedState {
        Arc::new(Mutex::new(Self::default()))
    }

    pub fn send(&self, address: &str, packet: RelayPacket) -> bool {
        self.clients
            .get(address)
            .is_some_and(|client| client.sender.try_send(packet).is_ok())
    }

    pub fn error(&self, address: &str, code: u16, message: impl Into<String>) {
        self.send(
            address,
            RelayPacket::Error {
                code,
                message: message.into(),
            },
        );
    }

    pub fn remove_client(&mut self, address: &str, connection_id: Uuid) {
        let owns_connection = self
            .clients
            .get(address)
            .is_some_and(|c| c.id == connection_id);

        if !owns_connection {
            return;
        }

        self.clients.remove(address);

        self.requests
            .retain(|_, request| request.from != address && request.to != address);

        let sessions: Vec<Uuid> = self
            .sessions
            .iter()
            .filter_map(|(id, session)| session.contains(address).then_some(*id))
            .collect();

        for session_id in sessions {
            if let Some(session) = self.sessions.remove(&session_id)
                && let Some(peer) = session.peer(address)
            {
                self.send(peer, RelayPacket::SessionClosed { session_id });
            }
        }
    }
}
