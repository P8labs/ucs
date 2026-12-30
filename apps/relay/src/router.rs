use ucs_protocol::{
    ClientPacket, RelayPacket,
    personal::{PersonalErrorCode, PersonalResponse},
};
use uuid::Uuid;

use crate::state::{ConnectionRequest, RelayState, Session};

pub fn route(state: &mut RelayState, address: &str, packet: ClientPacket) {
    match packet {
        ClientPacket::Hello { .. } | ClientPacket::Authenticate { .. } => {
            state.error(address, 400, "Authentication already completed");
        }

        ClientPacket::Personal { request } => {
            let response = PersonalResponse::error(
                request.request_id,
                PersonalErrorCode::PersonalModeRequired,
                "Personal relay operations are not enabled",
            );

            state.send(address, RelayPacket::PersonalResponse { response });
            // Send RelayPacket::PersonalResponse { response }
            // using the existing client response channel.
        }

        ClientPacket::Connect { address: target } => {
            connect(state, address, target);
        }

        ClientPacket::Accept { request_id } => {
            accept(state, address, request_id);
        }

        ClientPacket::Reject { request_id } => {
            reject(state, address, request_id);
        }

        ClientPacket::Data {
            session_id,
            payload,
        } => {
            forward(state, address, session_id, payload);
        }

        ClientPacket::Disconnect { session_id } => {
            disconnect(state, address, session_id);
        }

        ClientPacket::Ping { nonce } => {
            state.send(address, RelayPacket::Pong { nonce });
        }
    }
}

fn connect(state: &mut RelayState, from: &str, to: String) {
    if from == to {
        state.error(from, 400, "Cannot connect to yourself");
        return;
    }

    if !state.clients.contains_key(&to) {
        state.error(from, 404, "Recipient is offline");
        return;
    }

    let duplicate = state
        .requests
        .values()
        .any(|r| (r.from == from && r.to == to) || (r.from == to && r.to == from));

    if duplicate {
        state.error(from, 409, "Request already pending");
        return;
    }

    // Temporary per-user limit.
    let pending = state
        .requests
        .values()
        .filter(|r| r.from == from || r.to == from)
        .count();

    if pending >= 16 {
        state.error(from, 429, "Too many pending requests");
        return;
    }

    let incoming = state
        .requests
        .values()
        .filter(|r| r.from == to || r.to == to)
        .count();

    if incoming >= 16 {
        state.error(from, 429, "Recipient is busy");
        return;
    }

    let request_id = Uuid::new_v4();

    let sent = state.send(
        &to,
        RelayPacket::IncomingRequest {
            request_id,
            from: from.to_owned(),
        },
    );

    if !sent {
        state.error(from, 503, "Recipient unavailable");
        return;
    }

    state.requests.insert(
        request_id,
        ConnectionRequest {
            from: from.to_owned(),
            to,
        },
    );
}

fn accept(state: &mut RelayState, address: &str, request_id: Uuid) {
    let Some(request) = state.requests.get(&request_id) else {
        state.error(address, 404, "Request not found");
        return;
    };

    if request.to != address {
        state.error(address, 403, "Access denied");
        return;
    }

    let Some(request) = state.requests.remove(&request_id) else {
        return;
    };

    if !state.clients.contains_key(&request.from) {
        state.error(address, 404, "Sender is offline");
        return;
    }

    // One active conversation per user in v0.1.
    let busy = state
        .sessions
        .values()
        .any(|session| session.contains(&request.from) || session.contains(&request.to));

    if busy {
        state.error(address, 409, "User already in a session");
        state.error(&request.from, 409, "User already in a session");
        return;
    }

    let session_id = Uuid::new_v4();

    let initiator_notified = state.send(
        &request.from,
        RelayPacket::SessionCreated {
            session_id,
            peer: request.to.clone(),
            initiator: true,
        },
    );

    if !initiator_notified {
        state.error(address, 503, "Sender unavailable");
        return;
    }

    let responder_notified = state.send(
        &request.to,
        RelayPacket::SessionCreated {
            session_id,
            peer: request.from.clone(),
            initiator: false,
        },
    );

    if !responder_notified {
        state.send(&request.from, RelayPacket::SessionClosed { session_id });
        return;
    }

    state.sessions.insert(
        session_id,
        Session {
            initiator: request.from,
            responder: request.to,
        },
    );
}

fn reject(state: &mut RelayState, address: &str, request_id: Uuid) {
    let Some(request) = state.requests.get(&request_id) else {
        state.error(address, 404, "Request not found");
        return;
    };

    if request.to != address {
        state.error(address, 403, "Access denied");
        return;
    }

    if let Some(request) = state.requests.remove(&request_id) {
        state.send(&request.from, RelayPacket::RequestRejected { request_id });
    }
}

fn forward(state: &mut RelayState, address: &str, session_id: Uuid, payload: Vec<u8>) {
    let Some(session) = state.sessions.get(&session_id) else {
        state.error(address, 404, "Session not found");
        return;
    };

    let Some(peer) = session.peer(address) else {
        state.error(address, 403, "Access denied");
        return;
    };

    let peer = peer.to_owned();

    if !state.send(
        &peer,
        RelayPacket::Data {
            session_id,
            payload,
        },
    ) {
        // Don't silently lose a packet in an encrypted stream.
        disconnect(state, address, session_id);
    }
}

fn disconnect(state: &mut RelayState, address: &str, session_id: Uuid) {
    let Some(session) = state.sessions.get(&session_id) else {
        state.error(address, 404, "Session not found");
        return;
    };

    if !session.contains(address) {
        state.error(address, 403, "Access denied");
        return;
    }

    if let Some(session) = state.sessions.remove(&session_id) {
        state.send(
            &session.initiator,
            RelayPacket::SessionClosed { session_id },
        );

        state.send(
            &session.responder,
            RelayPacket::SessionClosed { session_id },
        );
    }
}
