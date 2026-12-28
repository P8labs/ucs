use uuid::Uuid;

pub enum Command {
    Connect(String),
    Accept(Option<Uuid>),
    Reject(Option<Uuid>),
    Requests,
    Disconnect,
    Status,
    Ping,
    Help,
    Quit,
    Message(String),
    Empty,
    Invalid(String),
}

impl Command {
    pub fn parse(input: &str) -> Self {
        let input = input.trim();

        if input.is_empty() {
            return Self::Empty;
        }

        if !input.starts_with('/') {
            return Self::Message(input.to_owned());
        }

        let (command, args) = input.split_once(' ').unwrap_or((input, ""));

        let args = args.trim();

        match command {
            "/connect" if !args.is_empty() => Self::Connect(args.to_owned()),

            "/connect" => Self::Invalid("Usage: /connect <address>".into()),

            "/accept" | "/reject" => {
                let id = if args.is_empty() {
                    None
                } else {
                    match Uuid::parse_str(args) {
                        Ok(id) => Some(id),
                        Err(_) => {
                            return Self::Invalid("Invalid request UUID".into());
                        }
                    }
                };

                if command == "/accept" {
                    Self::Accept(id)
                } else {
                    Self::Reject(id)
                }
            }

            "/requests" => Self::Requests,
            "/disconnect" => Self::Disconnect,
            "/status" => Self::Status,
            "/ping" => Self::Ping,
            "/help" => Self::Help,
            "/quit" => Self::Quit,

            _ => Self::Invalid(format!("Unknown command: {command}")),
        }
    }
}
