use std::time::{SystemTime, UNIX_EPOCH};

use uuid::Uuid;

use ucs_plugin_protocol::{
    MAX_TEXT_SIZE,
    v1::{
        ConversationId, ErrorCode, Message, MessageContent, MessageDirection, MessageId,
        MessageStatus, Participant, SendMessageRequest, SendMessageResponse, SendOutcome,
        message_content::Content,
    },
};

use crate::{
    account::AccountManager,
    config::PLUGIN_ID,
    conversation::{ECHO_CHAT, ECHO_GROUP, ECHO_NOTES},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageError {
    InvalidRequestId,
    InvalidConversation,
    AccountNotFound,
    AccountOffline,
    UnsupportedContent,
    InvalidText,
    ClockError,
}

impl MessageError {
    pub fn code(self) -> ErrorCode {
        match self {
            Self::AccountNotFound => ErrorCode::NotFound,

            Self::AccountOffline => ErrorCode::AccountOffline,

            Self::UnsupportedContent => ErrorCode::UnsupportedOperation,

            Self::ClockError => ErrorCode::Internal,

            _ => ErrorCode::InvalidArgument,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidRequestId => "Invalid message request ID",

            Self::InvalidConversation => "Invalid conversation",

            Self::AccountNotFound => "Account not found",

            Self::AccountOffline => "Account is disconnected",

            Self::UnsupportedContent => "Only text messages are supported",

            Self::InvalidText => "Invalid message text",

            Self::ClockError => "Unable to determine message timestamp",
        }
    }
}

fn validate_request_id(request_id: &str) -> Result<(), MessageError> {
    let id = Uuid::parse_str(request_id).map_err(|_| MessageError::InvalidRequestId)?;

    if id.is_nil() || id.to_string() != request_id {
        return Err(MessageError::InvalidRequestId);
    }

    Ok(())
}

fn validate_conversation(
    accounts: &AccountManager,
    conversation: &ConversationId,
) -> Result<(), MessageError> {
    let source = conversation
        .source
        .as_ref()
        .ok_or(MessageError::InvalidConversation)?;

    if source.plugin_id != PLUGIN_ID {
        return Err(MessageError::InvalidConversation);
    }

    accounts
        .get(&source.account_id)
        .map_err(|_| MessageError::AccountNotFound)?;

    if !accounts.is_connected(&source.account_id) {
        return Err(MessageError::AccountOffline);
    }

    if !matches!(
        conversation.external_id.as_str(),
        ECHO_CHAT | ECHO_NOTES | ECHO_GROUP
    ) {
        return Err(MessageError::InvalidConversation);
    }

    Ok(())
}

fn validate_content(content: &MessageContent) -> Result<(), MessageError> {
    match &content.content {
        Some(Content::Text(text)) => {
            if text.text.trim().is_empty() || text.text.len() > MAX_TEXT_SIZE {
                return Err(MessageError::InvalidText);
            }

            Ok(())
        }

        _ => Err(MessageError::UnsupportedContent),
    }
}

#[derive(Debug)]
pub struct SendResult {
    pub response: SendMessageResponse,
    pub incoming: Message,
}

pub fn send(
    accounts: &AccountManager,
    request: SendMessageRequest,
) -> Result<SendResult, MessageError> {
    validate_request_id(&request.request_id)?;

    let conversation = request
        .conversation
        .ok_or(MessageError::InvalidConversation)?;

    validate_conversation(accounts, &conversation)?;

    let content = request.content.ok_or(MessageError::UnsupportedContent)?;

    validate_content(&content)?;

    let timestamp = timestamp_ms()?;

    let outgoing_id = MessageId {
        conversation: Some(conversation.clone()),

        external_id: Uuid::new_v4().to_string(),
    };

    let incoming_id = MessageId {
        conversation: Some(conversation),

        external_id: Uuid::new_v4().to_string(),
    };

    let incoming = Message {
        id: Some(incoming_id),

        sender: Some(Participant {
            external_id: "echo-bot".into(),

            display_name: Some("Echo".into()),
        }),

        content: Some(content),

        direction: MessageDirection::Incoming as i32,

        status: MessageStatus::Delivered as i32,

        timestamp,

        edited_at: None,
    };

    let response = SendMessageResponse {
        request_id: request.request_id,

        outcome: SendOutcome::Accepted as i32,

        message_id: Some(outgoing_id),

        timestamp: Some(timestamp),

        error_message: None,
    };

    Ok(SendResult { response, incoming })
}

fn timestamp_ms() -> Result<i64, MessageError> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| MessageError::ClockError)?;

    i64::try_from(duration.as_millis()).map_err(|_| MessageError::ClockError)
}

#[cfg(test)]
mod tests {
    use super::*;

    use ucs_plugin_protocol::v1::{Source, TextContent};

    fn setup() -> (AccountManager, String) {
        let mut accounts = AccountManager::default();

        let id = Uuid::new_v4().to_string();

        accounts.connect(&id, "Echo").unwrap();

        (accounts, id)
    }

    fn request(account_id: &str, text: &str) -> SendMessageRequest {
        SendMessageRequest {
            request_id: Uuid::new_v4().to_string(),

            conversation: Some(ConversationId {
                source: Some(Source {
                    plugin_id: PLUGIN_ID.into(),

                    account_id: account_id.into(),
                }),

                external_id: ECHO_CHAT.into(),
            }),

            content: Some(MessageContent {
                content: Some(Content::Text(TextContent { text: text.into() })),
            }),
        }
    }

    #[test]
    fn accepts_text_message() {
        let (accounts, id) = setup();

        let result = send(&accounts, request(&id, "Hello UCS")).unwrap();

        assert_eq!(result.response.outcome, SendOutcome::Accepted as i32,);

        assert!(result.response.message_id.is_some());
    }

    #[test]
    fn echoes_original_content() {
        let (accounts, id) = setup();

        let request = request(&id, "Hello UCS");

        let expected = request.content.clone();

        let result = send(&accounts, request).unwrap();

        assert_eq!(result.incoming.content, expected,);

        assert_eq!(result.incoming.direction, MessageDirection::Incoming as i32,);
    }

    #[test]
    fn preserves_request_id() {
        let (accounts, id) = setup();

        let request = request(&id, "Hello");

        let expected = request.request_id.clone();

        let result = send(&accounts, request).unwrap();

        assert_eq!(result.response.request_id, expected,);
    }

    #[test]
    fn generates_distinct_message_ids() {
        let (accounts, id) = setup();

        let result = send(&accounts, request(&id, "Hello")).unwrap();

        assert_ne!(result.response.message_id, result.incoming.id,);
    }

    #[test]
    fn preserves_conversation_identity() {
        let (accounts, id) = setup();

        let request = request(&id, "Hello");

        let expected = request.conversation.clone();

        let result = send(&accounts, request).unwrap();

        assert_eq!(result.response.message_id.unwrap().conversation, expected,);

        assert_eq!(result.incoming.id.unwrap().conversation, expected,);
    }

    #[test]
    fn rejects_empty_text() {
        let (accounts, id) = setup();

        assert!(matches!(
            send(&accounts, request(&id, " "),),
            Err(MessageError::InvalidText)
        ));
    }

    #[test]
    fn rejects_oversized_text() {
        let (accounts, id) = setup();

        let text = "a".repeat(MAX_TEXT_SIZE + 1);

        assert!(matches!(
            send(&accounts, request(&id, &text),),
            Err(MessageError::InvalidText)
        ));
    }

    #[test]
    fn rejects_offline_account() {
        let (mut accounts, id) = setup();

        accounts.disconnect(&id).unwrap();

        assert!(matches!(
            send(&accounts, request(&id, "Hello"),),
            Err(MessageError::AccountOffline)
        ));
    }

    #[test]
    fn rejects_unknown_account() {
        let (accounts, _) = setup();

        let unknown = Uuid::new_v4().to_string();

        assert!(matches!(
            send(&accounts, request(&unknown, "Hello"),),
            Err(MessageError::AccountNotFound)
        ));
    }

    #[test]
    fn rejects_wrong_plugin() {
        let (accounts, id) = setup();

        let mut request = request(&id, "Hello");

        request
            .conversation
            .as_mut()
            .unwrap()
            .source
            .as_mut()
            .unwrap()
            .plugin_id = "org.ucs.other".into();

        assert!(matches!(
            send(&accounts, request),
            Err(MessageError::InvalidConversation)
        ));
    }

    #[test]
    fn rejects_unknown_conversation() {
        let (accounts, id) = setup();

        let mut request = request(&id, "Hello");

        request.conversation.as_mut().unwrap().external_id = "unknown".into();

        assert!(matches!(
            send(&accounts, request),
            Err(MessageError::InvalidConversation)
        ));
    }

    #[test]
    fn rejects_invalid_request_id() {
        let (accounts, id) = setup();

        let mut request = request(&id, "Hello");

        request.request_id = "invalid".into();

        assert!(matches!(
            send(&accounts, request),
            Err(MessageError::InvalidRequestId)
        ));
    }

    #[test]
    fn rejects_missing_content() {
        let (accounts, id) = setup();

        let mut request = request(&id, "Hello");

        request.content = None;

        assert!(matches!(
            send(&accounts, request),
            Err(MessageError::UnsupportedContent)
        ));
    }

    #[test]
    fn supports_unicode_text() {
        let (accounts, id) = setup();

        let request = request(&id, "नमस्ते UCS — こんにちは");

        let expected = request.content.clone();

        let result = send(&accounts, request).unwrap();

        assert_eq!(result.incoming.content, expected,);
    }
}
