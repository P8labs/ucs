use ucs_models::*;
use uuid::Uuid;

fn conversation(account_id: Uuid) -> ConversationId {
    ConversationId {
        source: Source::Plugin {
            plugin_id: "org.ucs.echo".into(),
            account_id,
        },
        external_id: "chat-123".into(),
    }
}

#[test]
fn accounts_have_unique_ids() {
    let first = Account::new("org.ucs.echo", "Personal");
    let second = Account::new("org.ucs.echo", "Work");

    assert_ne!(first.id, second.id);
}

#[test]
fn conversation_ids_are_account_scoped() {
    let first = conversation(Uuid::new_v4());
    let second = conversation(Uuid::new_v4());

    assert_ne!(first, second);
}

#[test]
fn conversation_identity_is_stable() {
    let account_id = Uuid::new_v4();

    let first = conversation(account_id);
    let second = conversation(account_id);

    assert_eq!(first, second);
}

#[test]
fn account_capabilities() {
    let mut account = Account::new("org.ucs.echo", "Echo");

    account.capabilities.push(Capability::SendText);

    assert!(account.supports(Capability::SendText));
    assert!(!account.supports(Capability::FetchHistory));
}

#[test]
fn send_requests_have_unique_ids() {
    let chat = conversation(Uuid::new_v4());

    let first = SendMessage::text(chat.clone(), "hello");
    let second = SendMessage::text(chat, "hello");

    assert_ne!(first.request_id, second.request_id);
}

#[test]
fn event_serialization_roundtrip() {
    let event = Event::AccountUpdated(Account::new("org.ucs.echo", "Echo"));

    let mut buffer = Vec::new();

    ciborium::into_writer(&event, &mut buffer).unwrap();

    let decoded: Event = ciborium::from_reader(buffer.as_slice()).unwrap();

    assert_eq!(event, decoded);
}
