use ucs_models::Capability;

use ucs_plugin_protocol::v1::{
    Capability as ProtoCapability, host_command::Command, plugin_event::Event,
};

pub fn from_proto_capability(capability: ProtoCapability) -> Option<Capability> {
    Some(match capability {
        ProtoCapability::Unspecified => return None,

        ProtoCapability::SendText => Capability::SendText,

        ProtoCapability::ReceiveText => Capability::ReceiveText,

        ProtoCapability::ListConversations => Capability::ListConversations,

        ProtoCapability::FetchHistory => Capability::FetchHistory,

        ProtoCapability::SendAttachments => Capability::SendAttachments,

        ProtoCapability::ReceiveAttachments => Capability::ReceiveAttachments,

        ProtoCapability::EditMessages => Capability::EditMessages,

        ProtoCapability::DeleteMessages => Capability::DeleteMessages,

        ProtoCapability::Reactions => Capability::Reactions,

        ProtoCapability::ReadReceipts => Capability::ReadReceipts,

        ProtoCapability::DeliveryReceipts => Capability::DeliveryReceipts,

        ProtoCapability::TypingIndicators => Capability::TypingIndicators,

        ProtoCapability::Presence => Capability::Presence,

        ProtoCapability::GroupConversations => Capability::GroupConversations,
    })
}

use ucs_plugin_protocol::v1::message_content;

pub fn command_capability(command: &Command) -> Option<Capability> {
    match command {
        Command::ListConversations(_) => Some(Capability::ListConversations),

        Command::ListMessages(_) => Some(Capability::FetchHistory),

        Command::SendMessage(request) => {
            match request
                .content
                .as_ref()
                .and_then(|content| content.content.as_ref())
            {
                Some(message_content::Content::Text(_)) => Some(Capability::SendText),

                Some(message_content::Content::Attachment(_)) => Some(Capability::SendAttachments),

                _ => None,
            }
        }

        Command::Initialize(_)
        | Command::Health(_)
        | Command::Shutdown(_)
        | Command::ConnectAccount(_)
        | Command::RestoreAccount(_)
        | Command::DisconnectAccount(_)
        | Command::RemoveAccount(_)
        | Command::AuthSubmit(_) => None,
    }
}

pub fn event_capability(event: &Event) -> Option<Capability> {
    match event {
        Event::ConversationUpdated(_) | Event::ConversationRemoved(_) => {
            Some(Capability::ListConversations)
        }

        Event::MessageReceived(received) => {
            match received
                .message
                .as_ref()
                .and_then(|message| message.content.as_ref())
                .and_then(|content| content.content.as_ref())
            {
                Some(message_content::Content::Attachment(_)) => {
                    Some(Capability::ReceiveAttachments)
                }

                _ => Some(Capability::ReceiveText),
            }
        }

        Event::MessageUpdated(_) => Some(Capability::EditMessages),

        Event::MessageDeleted(_) => Some(Capability::DeleteMessages),

        Event::AccountUpdated(_)
        | Event::AccountStatusChanged(_)
        | Event::AuthChallenge(_)
        | Event::AuthChallengeClosed(_)
        | Event::MessageStatusChanged(_) => None,
    }
}
