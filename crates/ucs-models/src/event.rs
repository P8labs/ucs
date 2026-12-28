use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    account::Account,
    conversation::{Conversation, ConversationId},
    message::{Message, MessageId, MessageStatus},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    AccountUpdated(Account),

    ConversationUpdated(Conversation),

    ConversationRemoved {
        id: ConversationId,
    },

    MessageReceived(Message),

    MessageUpdated(Message),

    MessageDeleted {
        id: MessageId,
    },

    MessageStatusChanged {
        id: MessageId,
        status: MessageStatus,
    },

    SendFailed {
        request_id: Uuid,
        reason: String,
    },

    SendAccepted {
        request_id: Uuid,
        message_id: MessageId,
    },

    PluginStatusChanged {
        plugin_id: String,
        running: bool,
    },
}
