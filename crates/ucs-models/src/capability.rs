use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    SendText,
    ReceiveText,

    ListConversations,
    FetchHistory,

    SendAttachments,
    ReceiveAttachments,

    EditMessages,
    DeleteMessages,

    Reactions,
    ReadReceipts,
    DeliveryReceipts,

    TypingIndicators,
    Presence,

    GroupConversations,
}
