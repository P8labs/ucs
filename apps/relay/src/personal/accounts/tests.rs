use super::{AccountManager, error::AccountError};

use ucs_models::{AccountStatus, Capability};

use uuid::Uuid;

const ECHO: &str = "org.ucs.echo";
const OTHER: &str = "org.ucs.other";

#[tokio::test]
async fn new_registry_is_empty() {
    let manager = AccountManager::new();

    assert_eq!(manager.count().await, 0);
    assert!(manager.list().await.is_empty());
}

#[tokio::test]
async fn creates_disconnected_account() {
    let manager = AccountManager::new();

    let account = manager
        .create(ECHO, "Personal", vec![Capability::SendText])
        .await
        .unwrap();

    assert!(!account.id.is_nil());
    assert_eq!(account.plugin_id, ECHO);
    assert_eq!(account.display_name, "Personal");

    assert_eq!(account.status, AccountStatus::Disconnected,);

    assert!(account.external_id.is_none());

    assert_eq!(manager.count().await, 1);
}

#[tokio::test]
async fn supports_multiple_accounts_per_plugin() {
    let manager = AccountManager::new();

    let first = manager.create(ECHO, "Personal", vec![]).await.unwrap();

    let second = manager.create(ECHO, "Work", vec![]).await.unwrap();

    assert_ne!(first.id, second.id);
    assert_eq!(manager.count().await, 2);
}

#[tokio::test]
async fn rejects_invalid_plugin_identifiers() {
    let manager = AccountManager::new();

    for plugin_id in [
        "",
        "ORG.UCS.ECHO",
        "../echo",
        "org..echo",
        "-echo",
        "echo-",
        "org.ucs/echo",
    ] {
        let result = manager.create(plugin_id, "Echo", vec![]).await;

        assert!(matches!(result, Err(AccountError::InvalidPluginId)));
    }

    assert_eq!(manager.count().await, 0);
}

#[tokio::test]
async fn rejects_invalid_display_names() {
    let manager = AccountManager::new();

    for name in ["", "   ", "Echo\nAccount", "Echo\x1b[31m"] {
        let result = manager.create(ECHO, name, vec![]).await;

        assert!(matches!(result, Err(AccountError::InvalidDisplayName)));
    }

    let long_name = "a".repeat(129);

    assert!(matches!(
        manager.create(ECHO, &long_name, vec![]).await,
        Err(AccountError::InvalidDisplayName)
    ));

    assert_eq!(manager.count().await, 0);
}

#[tokio::test]
async fn normalizes_display_name() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "  Personal  ", vec![]).await.unwrap();

    assert_eq!(account.display_name, "Personal");
}

#[tokio::test]
async fn deduplicates_capabilities() {
    let manager = AccountManager::new();

    let account = manager
        .create(
            ECHO,
            "Echo",
            vec![
                Capability::SendText,
                Capability::SendText,
                Capability::ReceiveText,
            ],
        )
        .await
        .unwrap();

    assert_eq!(account.capabilities.len(), 2);
}

#[tokio::test]
async fn retrieves_account_by_id() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    let stored = manager.get(account.id).await.unwrap();

    assert_eq!(stored.id, account.id);
    assert_eq!(stored.plugin_id, ECHO);
}

#[tokio::test]
async fn rejects_unknown_account() {
    let manager = AccountManager::new();

    assert!(matches!(
        manager.get(Uuid::new_v4()).await,
        Err(AccountError::NotFound)
    ));
}

#[tokio::test]
async fn enforces_plugin_ownership() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    assert!(manager.get_for_plugin(ECHO, account.id).await.is_ok());

    assert!(matches!(
        manager.get_for_plugin(OTHER, account.id).await,
        Err(AccountError::PluginMismatch)
    ));
}

#[tokio::test]
async fn updates_account_status() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    manager
        .update_status(ECHO, account.id, AccountStatus::Connected)
        .await
        .unwrap();

    let stored = manager.get(account.id).await.unwrap();

    assert_eq!(stored.status, AccountStatus::Connected,);
}

#[tokio::test]
async fn foreign_plugin_cannot_update_account() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    let result = manager
        .update_status(OTHER, account.id, AccountStatus::Connected)
        .await;

    assert!(matches!(result, Err(AccountError::PluginMismatch)));

    let stored = manager.get(account.id).await.unwrap();

    assert_eq!(stored.status, AccountStatus::Disconnected,);
}

#[tokio::test]
async fn removes_account() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    manager.remove(ECHO, account.id).await.unwrap();

    assert_eq!(manager.count().await, 0);

    assert!(matches!(
        manager.get(account.id).await,
        Err(AccountError::NotFound)
    ));
}

#[tokio::test]
async fn foreign_plugin_cannot_remove_account() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    assert!(matches!(
        manager.remove(OTHER, account.id).await,
        Err(AccountError::PluginMismatch)
    ));

    assert_eq!(manager.count().await, 1);
}

#[tokio::test]
async fn cloned_managers_share_accounts() {
    let manager = AccountManager::new();
    let cloned = manager.clone();

    let account = manager.create(ECHO, "Echo", vec![]).await.unwrap();

    assert!(cloned.get(account.id).await.is_ok());
}

#[tokio::test]
async fn enforces_account_capacity() {
    let manager = AccountManager::new();

    for index in 0..64 {
        manager
            .create(ECHO, &format!("Account {index}"), vec![])
            .await
            .unwrap();
    }

    assert!(matches!(
        manager.create(ECHO, "Overflow", vec![]).await,
        Err(AccountError::CapacityReached)
    ));

    assert_eq!(manager.count().await, 64);
}

#[tokio::test]
async fn concurrent_creation_respects_capacity() {
    let manager = AccountManager::new();
    let mut tasks = Vec::new();

    for index in 0..80 {
        let manager = manager.clone();

        tasks.push(tokio::spawn(async move {
            manager
                .create(ECHO, &format!("Account {index}"), vec![])
                .await
        }));
    }

    let mut created = 0;
    let mut rejected = 0;

    for task in tasks {
        match task.await.unwrap() {
            Ok(_) => created += 1,

            Err(AccountError::CapacityReached) => {
                rejected += 1;
            }

            other => {
                panic!("Unexpected result: {other:?}");
            }
        }
    }

    assert_eq!(created, 64);
    assert_eq!(rejected, 16);
    assert_eq!(manager.count().await, 64);
}

#[tokio::test]
async fn prevents_concurrent_account_operations() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Personal", vec![]).await.unwrap();

    let guard = manager.begin_operation(account.id).await.unwrap();

    assert!(matches!(
        manager.begin_operation(account.id).await,
        Err(AccountError::Busy)
    ));

    drop(guard);

    assert!(manager.begin_operation(account.id).await.is_ok());
}

#[tokio::test]
async fn different_accounts_can_operate_independently() {
    let manager = AccountManager::new();

    let first = manager.create(ECHO, "First", vec![]).await.unwrap();

    let second = manager.create(ECHO, "Second", vec![]).await.unwrap();

    let _first_guard = manager.begin_operation(first.id).await.unwrap();

    let _second_guard = manager.begin_operation(second.id).await.unwrap();
}

#[tokio::test]
async fn operation_guards_are_shared_between_clones() {
    let manager = AccountManager::new();
    let cloned = manager.clone();

    let account = manager.create(ECHO, "Personal", vec![]).await.unwrap();

    let _guard = manager.begin_operation(account.id).await.unwrap();

    assert!(matches!(
        cloned.begin_operation(account.id).await,
        Err(AccountError::Busy)
    ));
}

#[tokio::test]
async fn cannot_acquire_guard_for_unknown_account() {
    let manager = AccountManager::new();

    assert!(matches!(
        manager.begin_operation(Uuid::new_v4()).await,
        Err(AccountError::NotFound)
    ));
}

#[tokio::test]
async fn cancelled_operation_releases_local_guard() {
    let manager = AccountManager::new();

    let account = manager.create(ECHO, "Personal", vec![]).await.unwrap();

    let cloned = manager.clone();
    let account_id = account.id;

    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();

    let task = tokio::spawn(async move {
        let _guard = cloned.begin_operation(account_id).await.unwrap();

        ready_tx.send(()).unwrap();

        std::future::pending::<()>().await;
    });

    ready_rx.await.unwrap();

    task.abort();

    assert!(task.await.unwrap_err().is_cancelled());

    assert!(manager.begin_operation(account_id).await.is_ok());
}

async fn persistent_repository() -> (
    tempfile::TempDir,
    ucs_storage::Database,
    ucs_storage::accounts::AccountRepository,
) {
    use ucs_storage::{
        Database,
        accounts::AccountRepository,
        encryption::{StorageCipher, StorageKey},
    };

    let directory = tempfile::tempdir().unwrap();

    let database = Database::open(directory.path().join("accounts.db"))
        .await
        .unwrap();

    let cipher = StorageCipher::new(StorageKey::generate().unwrap());

    let repository = AccountRepository::new(database.pool().clone(), cipher);

    (directory, database, repository)
}

#[tokio::test]
async fn persistent_account_survives_manager_restart() {
    let (_directory, _database, repository) = persistent_repository().await;

    let manager = AccountManager::persistent(repository.clone())
        .await
        .unwrap();

    let account = manager
        .create("org.ucs.echo", "Personal", Vec::new())
        .await
        .unwrap();

    manager
        .update_status(&account.plugin_id, account.id, AccountStatus::Connected)
        .await
        .unwrap();

    drop(manager);

    let restored = AccountManager::persistent(repository).await.unwrap();

    let loaded = restored.get(account.id).await.unwrap();

    assert_eq!(loaded.id, account.id);
    assert_eq!(loaded.display_name, "Personal");

    assert_eq!(loaded.status, AccountStatus::Disconnected,);
}

#[tokio::test]
async fn disconnected_account_is_not_restored() {
    use ucs_storage::accounts::DesiredState;

    let (_directory, _database, repository) = persistent_repository().await;

    let manager = AccountManager::persistent(repository.clone())
        .await
        .unwrap();

    let account = manager
        .create("org.ucs.echo", "Personal", Vec::new())
        .await
        .unwrap();

    manager
        .set_desired_state(&account.plugin_id, account.id, DesiredState::Disconnected)
        .await
        .unwrap();

    drop(manager);

    let restored = AccountManager::persistent(repository).await.unwrap();

    assert!(
        restored
            .recovery_candidates_for("org.ucs.echo")
            .await
            .is_empty()
    );

    assert!(restored.get(account.id).await.is_ok());
}

#[tokio::test]
async fn pending_removal_survives_restart() {
    use ucs_storage::accounts::DesiredState;

    let (_directory, _database, repository) = persistent_repository().await;

    let manager = AccountManager::persistent(repository.clone())
        .await
        .unwrap();

    let account = manager
        .create("org.ucs.echo", "Personal", Vec::new())
        .await
        .unwrap();

    manager
        .set_desired_state(&account.plugin_id, account.id, DesiredState::Removing)
        .await
        .unwrap();

    drop(manager);

    let restored = AccountManager::persistent(repository).await.unwrap();

    assert_eq!(
        restored.recovery_candidates_for("org.ucs.echo").await,
        vec![(account.id, DesiredState::Removing)],
    );

    assert_eq!(
        restored
            .set_desired_state(&account.plugin_id, account.id, DesiredState::Connected,)
            .await,
        Err(AccountError::RemovalPending),
    );
}

#[tokio::test]
async fn removed_account_does_not_reappear() {
    let (_directory, _database, repository) = persistent_repository().await;

    let manager = AccountManager::persistent(repository.clone())
        .await
        .unwrap();

    let account = manager
        .create("org.ucs.echo", "Personal", Vec::new())
        .await
        .unwrap();

    manager
        .remove(&account.plugin_id, account.id)
        .await
        .unwrap();

    drop(manager);

    let restored = AccountManager::persistent(repository).await.unwrap();

    assert_eq!(restored.count().await, 0);
}
