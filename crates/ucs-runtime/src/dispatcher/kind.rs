use ucs_plugin_protocol::v1::{host_command::Command, plugin_response::Response};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    Initialize,
    Health,
    Shutdown,
    ConnectAccount,
    RestoreAccount,
    DisconnectAccount,
    RemoveAccount,
    AuthSubmit,
    ListConversations,
    SendMessage,
    ListMessages,
}

impl CommandKind {
    pub fn from_command(command: &Command) -> Self {
        match command {
            Command::Initialize(_) => Self::Initialize,
            Command::Health(_) => Self::Health,
            Command::Shutdown(_) => Self::Shutdown,

            Command::ConnectAccount(_) => Self::ConnectAccount,

            Command::RestoreAccount(_) => Self::RestoreAccount,

            Command::DisconnectAccount(_) => Self::DisconnectAccount,

            Command::RemoveAccount(_) => Self::RemoveAccount,

            Command::AuthSubmit(_) => Self::AuthSubmit,

            Command::ListConversations(_) => Self::ListConversations,

            Command::SendMessage(_) => Self::SendMessage,

            Command::ListMessages(_) => Self::ListMessages,
        }
    }

    pub fn matches_response(self, response: &Response) -> bool {
        matches!(
            (self, response),
            (_, Response::Error(_))
                | (Self::Initialize, Response::Initialize(_))
                | (Self::Health, Response::Health(_))
                | (Self::Shutdown, Response::Shutdown(_))
                | (Self::ConnectAccount, Response::ConnectAccount(_))
                | (Self::RestoreAccount, Response::RestoreAccount(_))
                | (Self::DisconnectAccount, Response::DisconnectAccount(_))
                | (Self::RemoveAccount, Response::RemoveAccount(_))
                | (Self::AuthSubmit, Response::AuthSubmit(_))
                | (Self::ListConversations, Response::ListConversations(_))
                | (Self::SendMessage, Response::SendMessage(_))
                | (Self::ListMessages, Response::ListMessages(_))
        )
    }
}
