use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    RelayMode,
    personal::{PersonalEvent, PersonalRequest, PersonalResponse},
};

pub const PROTOCOL_VERSION: u8 = 4;

#[derive(Debug, Serialize, Deserialize)]
pub struct Packet<T> {
    pub version: u8,
    pub body: T,
}

impl<T> Packet<T> {
    pub fn new(body: T) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            body,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ClientPacket {
    Hello {
        address: String,
        public_key: [u8; 32],
    },

    Authenticate {
        signature: Vec<u8>,
    },
    Connect {
        address: String,
    },

    Accept {
        request_id: Uuid,
    },

    Reject {
        request_id: Uuid,
    },

    Data {
        session_id: Uuid,
        payload: Vec<u8>,
    },

    Disconnect {
        session_id: Uuid,
    },

    Ping {
        nonce: u64,
    },

    Personal {
        request: PersonalRequest,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum RelayPacket {
    AuthChallenge {
        challenge: [u8; 32],
    },
    Welcome {
        address: String,
        mode: RelayMode,
    },

    IncomingRequest {
        request_id: Uuid,
        from: String,
    },

    SessionCreated {
        session_id: Uuid,
        peer: String,
        initiator: bool,
    },

    RequestRejected {
        request_id: Uuid,
    },

    Data {
        session_id: Uuid,
        payload: Vec<u8>,
    },

    SessionClosed {
        session_id: Uuid,
    },

    Pong {
        nonce: u64,
    },

    PersonalResponse {
        response: PersonalResponse,
    },

    PersonalEvent {
        event: PersonalEvent,
    },

    Error {
        code: u16,
        message: String,
    },
}
