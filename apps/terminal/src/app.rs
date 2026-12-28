use uuid::Uuid;

pub struct IncomingRequest {
    pub id: Uuid,
    pub from: String,
}

pub struct Session {
    pub id: Uuid,
    pub peer: String,
}

pub struct App {
    pub address: String,
    pub requests: Vec<IncomingRequest>,
    pub session: Option<Session>,
    pub ping_nonce: u64,
}

impl App {
    pub fn new(address: String) -> Self {
        Self {
            address,
            requests: Vec::new(),
            session: None,
            ping_nonce: 0,
        }
    }

    pub fn add_request(&mut self, id: Uuid, from: String) {
        self.requests.push(IncomingRequest { id, from });
    }

    pub fn request_id(&self, id: Option<Uuid>) -> Option<Uuid> {
        match id {
            Some(id) => self
                .requests
                .iter()
                .find(|request| request.id == id)
                .map(|request| request.id),

            None => self.requests.last().map(|request| request.id),
        }
    }

    pub fn remove_request(&mut self, id: Uuid) {
        self.requests.retain(|request| request.id != id);
    }

    pub fn set_session(&mut self, id: Uuid, peer: String) {
        self.requests.retain(|request| request.from != peer);

        self.session = Some(Session { id, peer });
    }

    pub fn close_session(&mut self, id: Uuid) {
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.session = None;
        }
    }

    pub fn next_ping_nonce(&mut self) -> u64 {
        self.ping_nonce = self.ping_nonce.wrapping_add(1);
        self.ping_nonce
    }
}
