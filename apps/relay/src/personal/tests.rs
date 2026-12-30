use super::*;

use ucs_crypto::Identity;
use ucs_models::{ConversationId, MessageContent, Source};
use uuid::Uuid;

use crate::security::OwnerIdentity;

fn personal_access() -> AccessControl {
    let identity = Identity::generate();

    let owner =
        OwnerIdentity::new("alice.com".to_string(), &hex::encode(identity.public_key())).unwrap();

    AccessControl::personal(owner)
}

fn request(operation: PersonalOperation) -> PersonalRequest {
    PersonalRequest {
        request_id: Uuid::new_v4(),
        operation,
    }
}

#[test]
fn native_client_cannot_subscribe() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut subscription,
    );

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    assert!(!subscription.is_subscribed());
}

#[test]
fn public_relay_cannot_subscribe() {
    let access = AccessControl::public();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut subscription,
    );

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::PersonalModeRequired,
            ..
        }
    ));

    assert!(!subscription.is_subscribed());
}

#[test]
fn owner_can_subscribe() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut subscription,
    );

    assert!(matches!(response.result, PersonalResult::Subscribed));

    assert!(subscription.is_subscribed());
}

#[test]
fn owner_can_unsubscribe() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    subscription.subscribe(&hub);

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::UnsubscribeEvents),
        &hub,
        &mut subscription,
    );

    assert!(matches!(response.result, PersonalResult::Unsubscribed));

    assert!(!subscription.is_subscribed());
}

fn all_operations() -> Vec<PersonalOperation> {
    let account_id = Uuid::new_v4();

    let conversation = ConversationId {
        source: Source::Plugin {
            plugin_id: "org.ucs.echo".to_owned(),
            account_id,
        },
        external_id: "echo-chat".to_owned(),
    };

    vec![
        PersonalOperation::ListPlugins,
        PersonalOperation::ListAccounts,
        PersonalOperation::AddAccount {
            plugin_id: "org.ucs.echo".to_owned(),
            display_name: "Echo".to_owned(),
        },
        PersonalOperation::RestoreAccount { account_id },
        PersonalOperation::DisconnectAccount { account_id },
        PersonalOperation::RemoveAccount { account_id },
        PersonalOperation::ListConversations {
            account_id,
            cursor: None,
            limit: 20,
        },
        PersonalOperation::SendMessage {
            conversation: conversation.clone(),
            content: MessageContent::Text {
                text: "Hello".to_owned(),
            },
        },
        PersonalOperation::ListMessages {
            conversation,
            cursor: None,
            limit: 20,
        },
        PersonalOperation::SubscribeEvents,
        PersonalOperation::UnsubscribeEvents,
    ]
}

#[test]
fn public_mode_rejects_every_personal_operation() {
    let access = AccessControl::public();
    let hub = PersonalEventHub::new();

    for role in [ClientRole::Native, ClientRole::Owner] {
        for operation in all_operations() {
            let mut subscription = PersonalSubscription::new();

            let request = request(operation);
            let request_id = request.request_id;

            let response = dispatch(&access, role, request, &hub, &mut subscription);

            assert_eq!(response.request_id, request_id,);

            assert!(matches!(
                response.result,
                PersonalResult::Error {
                    code: PersonalErrorCode::PersonalModeRequired,
                    ..
                }
            ));

            assert!(!subscription.is_subscribed());
        }
    }
}

#[test]
fn native_client_cannot_execute_personal_operations() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    for operation in all_operations() {
        let mut subscription = PersonalSubscription::new();

        let request = request(operation);
        let request_id = request.request_id;

        let response = dispatch(
            &access,
            ClientRole::Native,
            request,
            &hub,
            &mut subscription,
        );

        assert_eq!(response.request_id, request_id,);

        assert!(matches!(
            response.result,
            PersonalResult::Error {
                code: PersonalErrorCode::Unauthorized,
                ..
            }
        ));

        assert!(!subscription.is_subscribed());
    }
}

#[test]
fn owner_can_reach_every_personal_operation() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    for operation in all_operations() {
        let request = request(operation);
        let request_id = request.request_id;

        let response = dispatch(&access, ClientRole::Owner, request, &hub, &mut subscription);

        assert_eq!(response.request_id, request_id,);

        match response.result {
            PersonalResult::Error { code, .. } => {
                assert_eq!(code, PersonalErrorCode::UnsupportedOperation,);
            }

            PersonalResult::Subscribed => {
                assert!(subscription.is_subscribed());
            }

            PersonalResult::Unsubscribed => {
                assert!(!subscription.is_subscribed());
            }

            other => {
                panic!("Unexpected result: {other:?}");
            }
        }
    }
}

#[tokio::test]
async fn personal_events_are_isolated_to_subscribed_owner() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut owner = PersonalSubscription::new();
    let mut native = PersonalSubscription::new();
    let inactive = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut owner,
    );

    assert!(matches!(response.result, PersonalResult::Subscribed));

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut native,
    );

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    let receivers = hub
        .publish_model(ucs_models::Event::PluginStatusChanged {
            plugin_id: "org.ucs.echo".to_owned(),
            running: true,
        })
        .unwrap();

    assert_eq!(receivers, 1);

    let event = tokio::time::timeout(std::time::Duration::from_secs(1), owner.recv())
        .await
        .unwrap()
        .unwrap();

    assert!(matches!(
        event.event,
        ucs_protocol::personal::PersonalEventKind::Model(_)
    ));

    assert!(owner.is_subscribed());
    assert!(!native.is_subscribed());
    assert!(!inactive.is_subscribed());
}

#[test]
fn reconnect_does_not_inherit_subscription() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    {
        let mut original = PersonalSubscription::new();

        let response = dispatch(
            &access,
            ClientRole::Owner,
            request(PersonalOperation::SubscribeEvents),
            &hub,
            &mut original,
        );

        assert!(matches!(response.result, PersonalResult::Subscribed));

        assert!(original.is_subscribed());
    }

    let reconnected = PersonalSubscription::new();

    assert!(!reconnected.is_subscribed());

    let receivers = hub
        .publish_model(ucs_models::Event::PluginStatusChanged {
            plugin_id: "org.ucs.echo".to_owned(),
            running: true,
        })
        .unwrap();

    assert_eq!(receivers, 0);
}

#[tokio::test]
async fn owner_can_resubscribe_after_event_lag() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut subscription,
    );

    for _ in 0..512 {
        hub.publish_model(ucs_models::Event::PluginStatusChanged {
            plugin_id: "org.ucs.echo".to_owned(),
            running: true,
        })
        .unwrap();
    }

    let event = subscription.recv().await.unwrap();

    assert!(matches!(
        event.event,
        ucs_protocol::personal::PersonalEventKind::ResyncRequired
    ));

    assert!(!subscription.is_subscribed());

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &hub,
        &mut subscription,
    );

    assert!(matches!(response.result, PersonalResult::Subscribed));

    hub.publish_model(ucs_models::Event::PluginStatusChanged {
        plugin_id: "org.ucs.echo".to_owned(),
        running: false,
    })
    .unwrap();

    let event = tokio::time::timeout(std::time::Duration::from_secs(1), subscription.recv())
        .await
        .unwrap()
        .unwrap();

    match event.event {
        ucs_protocol::personal::PersonalEventKind::Model(model) => {
            assert!(matches!(
                *model,
                ucs_models::Event::PluginStatusChanged { running: false, .. }
            ));
        }

        other => panic!("Unexpected event: {other:?}"),
    }
}

#[test]
fn unauthorized_unsubscribe_does_not_mutate_state() {
    let access = personal_access();
    let hub = PersonalEventHub::new();

    let mut subscription = PersonalSubscription::new();

    subscription.subscribe(&hub);

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::UnsubscribeEvents),
        &hub,
        &mut subscription,
    );

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    assert!(subscription.is_subscribed());
}
