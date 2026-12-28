use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::conversation::ConversationId;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MessageId {
    pub conversation: ConversationId,
    pub external_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Participant {
    pub external_id: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessageContent {
    Text {
        text: String,
    },

    Attachment {
        reference: String,
        filename: Option<String>,
        mime_type: Option<String>,
        size_bytes: Option<u64>,
    },

    Unsupported {
        kind: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageDirection {
    Incoming,
    Outgoing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    Pending,
    Sent,
    Delivered,
    Read,
    Failed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: MessageId,

    pub sender: Participant,

    pub content: MessageContent,

    pub direction: MessageDirection,

    pub status: MessageStatus,

    pub timestamp: i64,

    pub edited_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendMessage {
    pub request_id: Uuid,

    pub conversation: ConversationId,

    pub content: MessageContent,
}

impl SendMessage {
    pub fn text(conversation: ConversationId, text: impl Into<String>) -> Self {
        Self {
            request_id: Uuid::new_v4(),
            conversation,
            content: MessageContent::Text { text: text.into() },
        }
    }
}
