use serde::{Deserialize, Serialize};
use uuid::Uuid;

use ucs_models::{
    Account, Capability, Conversation, ConversationId, Event, Message, MessageContent, MessageId,
};

pub const MAX_PERSONAL_TEXT_SIZE: usize = 16 * 1024;
pub const MAX_PERSONAL_PAGE_SIZE: u32 = 100;
pub const MAX_PERSONAL_CURSOR_SIZE: usize = 4096;
pub const MAX_ACCOUNT_DISPLAY_NAME_SIZE: usize = 128;
pub const MAX_EXTERNAL_ID_SIZE: usize = 1024;
pub const MAX_PENDING_PERSONAL_REQUESTS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginState {
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
    Backoff,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub state: PluginState,
    pub capabilities: Vec<Capability>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalRequest {
    pub request_id: Uuid,
    pub operation: PersonalOperation,
}

impl PersonalRequest {
    pub fn new(operation: PersonalOperation) -> Self {
        Self {
            request_id: Uuid::new_v4(),
            operation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountOperationOutcome {
    Accepted,
    Rejected,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum PersonalOperation {
    ListPlugins,

    ListAccounts,

    AddAccount {
        plugin_id: String,
        display_name: String,
    },

    RestoreAccount {
        account_id: Uuid,
    },

    DisconnectAccount {
        account_id: Uuid,
    },

    RemoveAccount {
        account_id: Uuid,
    },

    ListConversations {
        account_id: Uuid,
        cursor: Option<String>,
        limit: u32,
    },

    SendMessage {
        conversation: ConversationId,
        content: MessageContent,
    },

    ListMessages {
        conversation: ConversationId,
        cursor: Option<String>,
        limit: u32,
    },

    SubscribeEvents,

    UnsubscribeEvents,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalResponse {
    pub request_id: Uuid,
    pub result: PersonalResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum PersonalResult {
    Plugins {
        plugins: Vec<PluginSummary>,
    },

    AccountAdded {
        account: Account,
        outcome: AccountOperationOutcome,
    },

    Accounts {
        accounts: Vec<Account>,
    },

    AccountOperationCompleted {
        account: Account,
        outcome: AccountOperationOutcome,
    },

    AccountRemoved {
        account_id: Uuid,
    },

    Conversations {
        conversations: Vec<Conversation>,
        next_cursor: Option<String>,
    },

    MessageAccepted {
        message_id: MessageId,
        timestamp: Option<i64>,
    },

    MessageFailed {
        reason: String,
    },

    MessageOutcomeUnknown,

    Messages {
        messages: Vec<Message>,
        next_cursor: Option<String>,
    },

    Subscribed,

    Unsubscribed,

    Error {
        code: PersonalErrorCode,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonalErrorCode {
    InvalidArgument,
    Unauthorized,
    PersonalModeRequired,
    NotFound,
    AlreadyExists,
    PluginUnavailable,
    AccountOffline,
    AuthenticationRequired,
    UnsupportedOperation,
    PermissionDenied,
    Timeout,
    RateLimited,
    ResourceExhausted,
    Internal,
    AccountBusy,
}

impl PersonalResponse {
    pub fn new(request_id: Uuid, result: PersonalResult) -> Self {
        Self { request_id, result }
    }

    pub fn error(request_id: Uuid, code: PersonalErrorCode, message: impl Into<String>) -> Self {
        Self {
            request_id,
            result: PersonalResult::Error {
                code,
                message: message.into(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalEvent {
    pub event_id: Uuid,
    pub timestamp: i64,
    pub event: PersonalEventKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum PersonalEventKind {
    Model(Box<Event>),

    AccountRemoved { account_id: Uuid },

    ResyncRequired,
}

impl PersonalEvent {
    pub fn new(timestamp: i64, event: PersonalEventKind) -> Self {
        Self {
            event_id: Uuid::new_v4(),
            timestamp,
            event,
        }
    }
}
