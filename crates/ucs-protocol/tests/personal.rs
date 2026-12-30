use serde::{Serialize, de::DeserializeOwned};

use uuid::Uuid;

use ucs_protocol::{RelayMode, personal::*};

use ucs_models::{ConversationId, MessageContent, Source};

fn roundtrip<T>(value: &T) -> T
where
    T: Serialize + DeserializeOwned,
{
    let mut bytes = Vec::new();

    ciborium::into_writer(value, &mut bytes).unwrap();

    ciborium::from_reader(bytes.as_slice()).unwrap()
}

fn conversation() -> ConversationId {
    ConversationId {
        source: Source::Plugin {
            plugin_id: "org.ucs.echo".into(),
            account_id: Uuid::new_v4(),
        },

        external_id: "echo-chat".into(),
    }
}

#[test]
fn generates_unique_request_ids() {
    let first = PersonalRequest::new(PersonalOperation::ListPlugins);

    let second = PersonalRequest::new(PersonalOperation::ListPlugins);

    assert_ne!(first.request_id, second.request_id,);

    assert!(!first.request_id.is_nil());
}

#[test]
fn roundtrips_list_plugins() {
    let request = PersonalRequest::new(PersonalOperation::ListPlugins);

    let decoded = roundtrip(&request);

    assert_eq!(decoded.request_id, request.request_id,);

    assert!(matches!(decoded.operation, PersonalOperation::ListPlugins));
}

#[test]
fn roundtrips_add_account() {
    let request = PersonalRequest::new(PersonalOperation::AddAccount {
        plugin_id: "org.ucs.echo".into(),
        display_name: "Echo".into(),
    });

    let decoded = roundtrip(&request);

    assert!(matches!(
        decoded.operation,
        PersonalOperation::AddAccount {
            plugin_id,
            display_name,
        } if plugin_id == "org.ucs.echo"
            && display_name == "Echo"
    ));
}

#[test]
fn roundtrips_conversation_request() {
    let account_id = Uuid::new_v4();

    let request = PersonalRequest::new(PersonalOperation::ListConversations {
        account_id,
        cursor: Some("next-page".into()),
        limit: 20,
    });

    let decoded = roundtrip(&request);

    assert!(matches!(
        decoded.operation,
        PersonalOperation::ListConversations {
            account_id: id,
            cursor: Some(cursor),
            limit: 20,
        } if id == account_id
            && cursor == "next-page"
    ));
}

#[test]
fn roundtrips_send_message() {
    let conversation = conversation();

    let request = PersonalRequest::new(PersonalOperation::SendMessage {
        conversation: conversation.clone(),

        content: MessageContent::Text {
            text: "Hello UCS".into(),
        },
    });

    let decoded = roundtrip(&request);

    assert!(matches!(
        decoded.operation,
        PersonalOperation::SendMessage {
            conversation: id,
            content: MessageContent::Text { text },
        } if id == conversation
            && text == "Hello UCS"
    ));
}

#[test]
fn preserves_response_request_id() {
    let id = Uuid::new_v4();

    let response = PersonalResponse::new(id, PersonalResult::Subscribed);

    let decoded = roundtrip(&response);

    assert_eq!(decoded.request_id, id);

    assert!(matches!(decoded.result, PersonalResult::Subscribed));
}

#[test]
fn roundtrips_error_response() {
    let id = Uuid::new_v4();

    let response = PersonalResponse::error(
        id,
        PersonalErrorCode::Unauthorized,
        "Owner authorization required",
    );

    let decoded = roundtrip(&response);

    assert_eq!(decoded.request_id, id);

    assert!(matches!(
        decoded.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            message,
        } if message == "Owner authorization required"
    ));
}

#[test]
fn roundtrips_unknown_message_outcome() {
    let response = PersonalResponse::new(Uuid::new_v4(), PersonalResult::MessageOutcomeUnknown);

    let decoded = roundtrip(&response);

    assert!(matches!(
        decoded.result,
        PersonalResult::MessageOutcomeUnknown
    ));
}

#[test]
fn roundtrips_empty_accounts() {
    let response = PersonalResponse::new(
        Uuid::new_v4(),
        PersonalResult::Accounts {
            accounts: Vec::new(),
        },
    );

    let decoded = roundtrip(&response);

    assert!(matches!(
        decoded.result,
        PersonalResult::Accounts { accounts }
            if accounts.is_empty()
    ));
}

#[test]
fn roundtrips_account_removed_event() {
    let account_id = Uuid::new_v4();

    let event = PersonalEvent::new(
        1_700_000_000_000,
        PersonalEventKind::AccountRemoved { account_id },
    );

    let decoded = roundtrip(&event);

    assert_eq!(decoded.event_id, event.event_id,);

    assert_eq!(decoded.timestamp, event.timestamp,);

    assert!(matches!(
        decoded.event,
        PersonalEventKind::AccountRemoved {
            account_id: id,
        } if id == account_id
    ));
}

#[test]
fn roundtrips_resync_event() {
    let event = PersonalEvent::new(1_700_000_000_000, PersonalEventKind::ResyncRequired);

    let decoded = roundtrip(&event);

    assert!(matches!(decoded.event, PersonalEventKind::ResyncRequired));
}

#[test]
fn defaults_to_public_mode() {
    assert_eq!(RelayMode::default(), RelayMode::Public,);
}

#[test]
fn roundtrips_personal_mode() {
    let mode = roundtrip(&RelayMode::Personal);

    assert_eq!(mode, RelayMode::Personal,);
}
