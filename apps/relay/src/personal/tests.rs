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

#[tokio::test]
async fn native_client_cannot_subscribe() {
    let access = personal_access();
    let service = PersonalService::new();
    // let hub = service.events();

    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    assert!(!subscription.is_subscribed());
}

#[tokio::test]
async fn public_relay_cannot_subscribe() {
    let access = AccessControl::public();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::PersonalModeRequired,
            ..
        }
    ));

    assert!(!subscription.is_subscribed());
}
#[tokio::test]
async fn owner_can_subscribe() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    assert!(!subscription.is_subscribed());

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(response.result, PersonalResult::Subscribed));

    assert!(subscription.is_subscribed());
}

#[tokio::test]
async fn owner_can_unsubscribe() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    // Establish an active subscription.
    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(response.result, PersonalResult::Subscribed));

    assert!(subscription.is_subscribed());

    // Remove the active subscription.
    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::UnsubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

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

#[tokio::test]
async fn public_mode_rejects_every_personal_operation() {
    let access = AccessControl::public();
    let service = PersonalService::new();

    for role in [ClientRole::Native, ClientRole::Owner] {
        for operation in all_operations() {
            let mut subscription = PersonalSubscription::new();

            let request = request(operation);
            let request_id = request.request_id;

            let response = dispatch(&access, role, request, &service, &mut subscription).await;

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

#[tokio::test]
async fn native_client_cannot_execute_personal_operations() {
    let access = personal_access();
    let service = PersonalService::new();

    for operation in all_operations() {
        let mut subscription = PersonalSubscription::new();

        let request = request(operation);
        let request_id = request.request_id;

        let response = dispatch(
            &access,
            ClientRole::Native,
            request,
            &service,
            &mut subscription,
        )
        .await;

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

#[tokio::test]
async fn owner_can_reach_every_personal_operation() {
    let access = personal_access();
    let service = PersonalService::new();

    let mut subscription = PersonalSubscription::new();

    for operation in all_operations() {
        let expected_error = match &operation {
            PersonalOperation::AddAccount { .. } => PersonalErrorCode::PluginUnavailable,

            PersonalOperation::RestoreAccount { account_id }
            | PersonalOperation::DisconnectAccount { account_id }
            | PersonalOperation::RemoveAccount { account_id } => {
                if account_id.is_nil() {
                    PersonalErrorCode::InvalidArgument
                } else if cfg!(target_os = "linux") {
                    PersonalErrorCode::NotFound
                } else {
                    PersonalErrorCode::PluginUnavailable
                }
            }

            _ => PersonalErrorCode::UnsupportedOperation,
        };

        let request = request(operation);
        let request_id = request.request_id;

        let response = dispatch(
            &access,
            ClientRole::Owner,
            request,
            &service,
            &mut subscription,
        )
        .await;

        assert_eq!(response.request_id, request_id,);

        match response.result {
            PersonalResult::Error { code, .. } => {
                assert_eq!(code, expected_error);
            }
            PersonalResult::Accounts { accounts } => {
                assert!(accounts.is_empty());
            }
            PersonalResult::Plugins { plugins } => {
                assert!(plugins.is_empty());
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
async fn owner_can_list_empty_accounts() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::ListAccounts),
        &service,
        &mut subscription,
    )
    .await;

    match response.result {
        PersonalResult::Accounts { accounts } => {
            assert!(accounts.is_empty());
        }

        other => {
            panic!("Unexpected result: {other:?}");
        }
    }
}

#[tokio::test]
async fn owner_can_list_registered_accounts() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let account = service
        .accounts()
        .create(
            "org.ucs.echo",
            "Personal",
            vec![ucs_models::Capability::SendText],
        )
        .await
        .unwrap();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::ListAccounts),
        &service,
        &mut subscription,
    )
    .await;

    match response.result {
        PersonalResult::Accounts { accounts } => {
            assert_eq!(accounts.len(), 1);
            assert_eq!(accounts[0].id, account.id);

            assert_eq!(accounts[0].display_name, "Personal",);
        }

        other => {
            panic!("Unexpected result: {other:?}");
        }
    }
}
#[tokio::test]
async fn owner_can_list_plugins_without_manager() {
    let access = personal_access();
    let service = PersonalService::new();

    let mut subscription = PersonalSubscription::new();

    let request = request(PersonalOperation::ListPlugins);

    let request_id = request.request_id;

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request,
        &service,
        &mut subscription,
    )
    .await;

    assert_eq!(response.request_id, request_id,);

    match response.result {
        PersonalResult::Plugins { plugins } => {
            assert!(plugins.is_empty());
        }

        other => {
            panic!("Unexpected result: {other:?}");
        }
    }

    assert!(!subscription.is_subscribed());
}

#[tokio::test]
async fn native_client_cannot_list_plugins() {
    let access = personal_access();
    let service = PersonalService::new();

    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::ListPlugins),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));
}

#[tokio::test]
async fn public_relay_cannot_list_plugins() {
    let access = AccessControl::public();
    let service = PersonalService::new();

    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::ListPlugins),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::PersonalModeRequired,
            ..
        }
    ));
}

#[tokio::test]
async fn cloned_services_share_event_hub() {
    let service = PersonalService::new();
    let cloned = service.clone();

    let mut subscription = PersonalSubscription::new();

    subscription.subscribe(service.events());

    cloned
        .events()
        .publish_model(ucs_models::Event::PluginStatusChanged {
            plugin_id: "org.ucs.echo".to_owned(),
            running: true,
        })
        .unwrap();

    let event = tokio::time::timeout(std::time::Duration::from_secs(1), subscription.recv())
        .await
        .unwrap()
        .unwrap();

    assert!(matches!(
        event.event,
        ucs_protocol::personal::PersonalEventKind::Model(_)
    ));
}

#[tokio::test]
async fn personal_events_are_isolated_to_subscribed_owner() {
    let access = personal_access();
    let service = PersonalService::new();

    let mut owner = PersonalSubscription::new();
    let mut native = PersonalSubscription::new();
    let inactive = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut owner,
    )
    .await;

    assert!(matches!(response.result, PersonalResult::Subscribed));

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut native,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    let receivers = service
        .events()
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

#[tokio::test]
async fn reconnect_does_not_inherit_subscription() {
    let access = personal_access();
    let service = PersonalService::new();

    {
        let mut original = PersonalSubscription::new();

        let response = dispatch(
            &access,
            ClientRole::Owner,
            request(PersonalOperation::SubscribeEvents),
            &service,
            &mut original,
        )
        .await;

        assert!(matches!(response.result, PersonalResult::Subscribed));

        assert!(original.is_subscribed());
    }

    let reconnected = PersonalSubscription::new();

    assert!(!reconnected.is_subscribed());

    let receivers = service
        .events()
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
    let service = PersonalService::new();

    let mut subscription = PersonalSubscription::new();

    dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::SubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

    for _ in 0..512 {
        service
            .events()
            .publish_model(ucs_models::Event::PluginStatusChanged {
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
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(response.result, PersonalResult::Subscribed));

    service
        .events()
        .publish_model(ucs_models::Event::PluginStatusChanged {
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

#[tokio::test]
async fn unauthorized_unsubscribe_does_not_mutate_state() {
    let access = personal_access();
    let service = PersonalService::new();

    let mut subscription = PersonalSubscription::new();

    subscription.subscribe(service.events());

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::UnsubscribeEvents),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    assert!(subscription.is_subscribed());
}

#[tokio::test]
async fn add_account_requires_plugin_runtime() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::AddAccount {
            plugin_id: "org.ucs.echo".to_owned(),
            display_name: "Personal".to_owned(),
        }),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::PluginUnavailable,
            ..
        }
    ));

    assert!(service.accounts().list().await.is_empty());
}

#[tokio::test]
async fn add_account_rejects_invalid_plugin_id() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::AddAccount {
            plugin_id: "../echo".to_owned(),
            display_name: "Personal".to_owned(),
        }),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::InvalidArgument,
            ..
        }
    ));

    assert!(service.accounts().list().await.is_empty());
}

#[tokio::test]
async fn add_account_rejects_invalid_display_name() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::AddAccount {
            plugin_id: "org.ucs.echo".to_owned(),
            display_name: " \n ".to_owned(),
        }),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::InvalidArgument,
            ..
        }
    ));

    assert!(service.accounts().list().await.is_empty());
}

#[tokio::test]
async fn native_client_cannot_create_account() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::AddAccount {
            plugin_id: "org.ucs.echo".to_owned(),
            display_name: "Personal".to_owned(),
        }),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    assert!(service.accounts().list().await.is_empty());
}

#[tokio::test]
async fn unauthorized_add_account_is_not_validated() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let response = dispatch(
        &access,
        ClientRole::Native,
        request(PersonalOperation::AddAccount {
            plugin_id: String::new(),
            display_name: String::new(),
        }),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::Unauthorized,
            ..
        }
    ));

    assert!(service.accounts().list().await.is_empty());
}

// #[cfg(target_os = "linux")]
// #[tokio::test]
// #[ignore = "Requires packaged Echo plugin and Linux sandbox"]
// async fn owner_can_manage_live_echo_account() {
//     use crate::plugins::{PluginConfig, PluginManager};
//     use std::sync::Arc;
//     use tokio::sync::RwLock;
//     use ucs_protocol::personal::AccountOperationOutcome;

//     let packages_directory = tempfile::tempdir().unwrap().path().join("packages");
//     let data_directory = tempfile::tempdir().unwrap();

//     let config = PluginConfig {
//         data_directory: data_directory.path().to_path_buf(),
//     };

//     let mut manager = PluginManager::new(config).unwrap();

//     manager.start_all().await.unwrap();

//     let manager = Arc::new(RwLock::new(manager));

//     let service = PersonalService::new();

//     let access = personal_access();
//     let mut subscription = PersonalSubscription::new();

//     let response = dispatch(
//         &access,
//         ClientRole::Owner,
//         request(PersonalOperation::AddAccount {
//             plugin_id: "org.ucs.echo".to_owned(),
//             display_name: "Integration Test".to_owned(),
//         }),
//         &service,
//         &mut subscription,
//     )
//     .await;
//     let lifecycle_responses = match &response.result {
//         PersonalResult::AccountAdded {
//             account,
//             outcome: AccountOperationOutcome::Accepted,
//         } => {
//             let account_id = account.id;

//             let mut responses = Vec::new();

//             for operation in [
//                 PersonalOperation::DisconnectAccount { account_id },
//                 PersonalOperation::RestoreAccount { account_id },
//                 PersonalOperation::RemoveAccount { account_id },
//             ] {
//                 responses.push(
//                     dispatch(
//                         &access,
//                         ClientRole::Owner,
//                         request(operation),
//                         &service,
//                         &mut subscription,
//                     )
//                     .await,
//                 );
//             }

//             Some((account_id, responses))
//         }

//         _ => None,
//     };

//     let remaining_accounts = service.accounts().list().await;

//     // Clean up before asserting the operation result.
//     manager.write().await.shutdown().await.unwrap();

//     let (account_id, responses) = lifecycle_responses.expect("Account creation must succeed");

//     assert_eq!(responses.len(), 3);

//     for response in &responses[..2] {
//         match &response.result {
//             PersonalResult::AccountOperationCompleted { account, outcome } => {
//                 use ucs_protocol::personal::AccountOperationOutcome;

//                 assert_eq!(account.id, account_id);

//                 assert_eq!(*outcome, AccountOperationOutcome::Accepted,);
//             }

//             other => {
//                 panic!("Unexpected lifecycle result: {other:?}");
//             }
//         }
//     }

//     assert!(matches!(
//         &responses[2].result,
//         PersonalResult::AccountRemoved {
//             account_id: removed_id,
//         } if *removed_id == account_id
//     ));

//     assert!(remaining_accounts.is_empty());

//     match response.result {
//         PersonalResult::AccountAdded { account, outcome } => {
//             use ucs_protocol::personal::AccountOperationOutcome;

//             assert_eq!(outcome, AccountOperationOutcome::Accepted,);

//             assert_eq!(account.plugin_id, "org.ucs.echo",);

//             assert_eq!(account.display_name, "Integration Test",);

//             assert!(!account.id.is_nil());

//             assert_eq!(account.status, ucs_models::AccountStatus::Connecting,);
//         }

//         other => {
//             panic!("Unexpected response: {other:?}");
//         }
//     }
// }

#[cfg(target_os = "linux")]
#[tokio::test]
async fn lifecycle_operations_require_existing_account() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let account_id = Uuid::new_v4();

    for operation in [
        PersonalOperation::RestoreAccount { account_id },
        PersonalOperation::DisconnectAccount { account_id },
        PersonalOperation::RemoveAccount { account_id },
    ] {
        let response = dispatch(
            &access,
            ClientRole::Owner,
            request(operation),
            &service,
            &mut subscription,
        )
        .await;

        assert!(matches!(
            response.result,
            PersonalResult::Error {
                code: PersonalErrorCode::NotFound,
                ..
            }
        ));
    }
}

#[tokio::test]
async fn lifecycle_operations_reject_nil_account_id() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let account_id = Uuid::nil();

    for operation in [
        PersonalOperation::RestoreAccount { account_id },
        PersonalOperation::DisconnectAccount { account_id },
        PersonalOperation::RemoveAccount { account_id },
    ] {
        let response = dispatch(
            &access,
            ClientRole::Owner,
            request(operation),
            &service,
            &mut subscription,
        )
        .await;

        assert!(matches!(
            response.result,
            PersonalResult::Error {
                code: PersonalErrorCode::InvalidArgument,
                ..
            }
        ));
    }
}

#[tokio::test]
async fn unavailable_plugin_does_not_remove_account() {
    let access = personal_access();
    let service = PersonalService::new();
    let mut subscription = PersonalSubscription::new();

    let account = service
        .accounts()
        .create("org.ucs.echo", "Personal", vec![])
        .await
        .unwrap();

    let response = dispatch(
        &access,
        ClientRole::Owner,
        request(PersonalOperation::RemoveAccount {
            account_id: account.id,
        }),
        &service,
        &mut subscription,
    )
    .await;

    assert!(matches!(
        response.result,
        PersonalResult::Error {
            code: PersonalErrorCode::PluginUnavailable,
            ..
        }
    ));

    assert!(service.accounts().get(account.id).await.is_ok());
}
