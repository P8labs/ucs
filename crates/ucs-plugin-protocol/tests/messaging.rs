use prost::Message as ProstMessage;

use ucs_plugin_protocol::v1::{
    AttachmentContent, Conversation, ConversationId, ConversationKind, ListMessagesRequest,
    ListMessagesResponse, Message, MessageContent, MessageDirection, MessageId, MessageReceived,
    MessageStatus, MessageStatusChanged, Participant, SendMessageRequest, SendMessageResponse,
    SendOutcome, Source, TextContent, message_content,
};

const ACCOUNT_ID: &str = "550e8400-e29b-41d4-a716-446655440000";

const REQUEST_ID: &str = "550e8400-e29b-41d4-a716-446655440001";

fn conversation_id() -> ConversationId {
    ConversationId {
        source: Some(Source {
            plugin_id: "org.ucs.whatsapp".into(),
            account_id: ACCOUNT_ID.into(),
        }),
        external_id: "chat-123".into(),
    }
}

fn message_id() -> MessageId {
    MessageId {
        conversation: Some(conversation_id()),
        external_id: "message-456".into(),
    }
}

fn text_content() -> MessageContent {
    MessageContent {
        content: Some(message_content::Content::Text(TextContent {
            text: "Hello UCS".into(),
        })),
    }
}

fn sample_message() -> Message {
    Message {
        id: Some(message_id()),

        sender: Some(Participant {
            external_id: "user-123".into(),
            display_name: Some("Test User".into()),
        }),

        content: Some(text_content()),

        direction: MessageDirection::Incoming as i32,

        status: MessageStatus::Delivered as i32,

        timestamp: 1800000000000,

        edited_at: None,
    }
}

fn roundtrip<T>(value: T)
where
    T: ProstMessage + Default + PartialEq + std::fmt::Debug,
{
    let bytes = value.encode_to_vec();

    let decoded = T::decode(bytes.as_slice()).unwrap();

    assert_eq!(value, decoded);
}

#[test]
fn conversation_roundtrip() {
    roundtrip(Conversation {
        id: Some(conversation_id()),
        title: "Test Conversation".into(),
        kind: ConversationKind::Direct as i32,
        unread_count: Some(2),
        last_activity: Some(1800000000000),
    });
}

#[test]
fn message_roundtrip() {
    roundtrip(sample_message());
}

#[test]
fn send_message_request_roundtrip() {
    roundtrip(SendMessageRequest {
        request_id: REQUEST_ID.into(),
        conversation: Some(conversation_id()),
        content: Some(text_content()),
    });
}

#[test]
fn send_message_response_roundtrip() {
    roundtrip(SendMessageResponse {
        request_id: REQUEST_ID.into(),
        outcome: SendOutcome::Accepted as i32,
        message_id: Some(message_id()),
        timestamp: Some(1800000000000),
        error_message: None,
    });
}

#[test]
fn unknown_send_outcome_roundtrip() {
    roundtrip(SendMessageResponse {
        request_id: REQUEST_ID.into(),
        outcome: SendOutcome::Unknown as i32,
        message_id: None,
        timestamp: None,
        error_message: Some("Connection lost before confirmation".into()),
    });
}

#[test]
fn message_received_event_roundtrip() {
    roundtrip(MessageReceived {
        message: Some(sample_message()),
    });
}

#[test]
fn message_status_event_roundtrip() {
    roundtrip(MessageStatusChanged {
        id: Some(message_id()),
        status: MessageStatus::Read as i32,
        timestamp: Some(1800000000000),
    });
}

#[test]
fn history_request_roundtrip() {
    roundtrip(ListMessagesRequest {
        conversation: Some(conversation_id()),
        cursor: Some("test-cursor".into()),
        limit: 50,
    });
}

#[test]
fn history_response_roundtrip() {
    roundtrip(ListMessagesResponse {
        messages: vec![sample_message()],
        next_cursor: Some("next-cursor".into()),
    });
}

#[test]
fn attachment_content_roundtrip() {
    roundtrip(MessageContent {
        content: Some(message_content::Content::Attachment(AttachmentContent {
            reference: "attachment-123".into(),
            filename: Some("photo.jpg".into()),
            mime_type: Some("image/jpeg".into()),
            size_bytes: Some(102400),
        })),
    });
}

#[test]
fn conversation_ids_are_account_scoped() {
    let first = conversation_id();

    let mut second = conversation_id();

    second.source.as_mut().unwrap().account_id = "550e8400-e29b-41d4-a716-446655440099".into();

    assert_ne!(first, second);
}

#[test]
fn missing_unread_count_differs_from_zero() {
    let unknown = Conversation {
        unread_count: None,
        ..Default::default()
    };

    let zero = Conversation {
        unread_count: Some(0),
        ..Default::default()
    };

    assert_ne!(unknown, zero);

    roundtrip(unknown);
    roundtrip(zero);
}
