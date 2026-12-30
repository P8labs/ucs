use super::*;

use uuid::Uuid;

use ucs_models::AccountStatus;

use crate::{
    Database,
    encryption::{StorageCipher, StorageKey},
};

async fn setup() -> (tempfile::TempDir, Database, AccountRepository) {
    let directory = tempfile::tempdir().unwrap();

    let database = Database::open(directory.path().join("test.db"))
        .await
        .unwrap();

    let cipher = StorageCipher::new(StorageKey::generate().unwrap());

    let repository = AccountRepository::new(database.pool().clone(), cipher);

    (directory, database, repository)
}

fn account() -> StoredAccount {
    StoredAccount {
        id: Uuid::new_v4(),
        plugin_id: "org.ucs.echo".into(),
        display_name: "Personal account".into(),
        external_id: Some("external-user-id".into()),
        capabilities: Vec::new(),
        desired_state: DesiredState::Connected,
    }
}

#[tokio::test]
async fn insert_and_read_account() {
    let (_directory, _database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    let loaded = repository.get(account.id).await.unwrap();

    assert_eq!(loaded.id, account.id);
    assert_eq!(loaded.plugin_id, account.plugin_id);
    assert_eq!(loaded.display_name, account.display_name,);
    assert_eq!(loaded.external_id, account.external_id,);
    assert_eq!(loaded.desired_state, DesiredState::Connected,);
}

#[tokio::test]
async fn duplicate_account_is_rejected() {
    let (_directory, _database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    assert!(repository.insert(&account).await.is_err());
}

#[tokio::test]
async fn account_can_be_updated() {
    let (_directory, _database, repository) = setup().await;

    let mut account = account();

    repository.insert(&account).await.unwrap();

    account.display_name = "Updated name".into();
    account.desired_state = DesiredState::Disconnected;

    repository.update(&account).await.unwrap();

    let loaded = repository.get(account.id).await.unwrap();

    assert_eq!(loaded.display_name, "Updated name",);

    assert_eq!(loaded.desired_state, DesiredState::Disconnected,);
}

#[tokio::test]
async fn account_can_be_removed() {
    let (_directory, _database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    repository
        .remove(&account.plugin_id, account.id)
        .await
        .unwrap();

    assert!(matches!(
        repository.get(account.id).await,
        Err(AccountRepositoryError::NotFound)
    ));
}

#[tokio::test]
async fn wrong_plugin_cannot_remove_account() {
    let (_directory, _database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    assert!(
        repository
            .remove("org.ucs.other", account.id)
            .await
            .is_err()
    );

    assert!(repository.get(account.id).await.is_ok());
}

#[tokio::test]
async fn restored_account_is_disconnected() {
    let (_directory, _database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    let restored = repository.get(account.id).await.unwrap().into_account();

    assert_eq!(restored.status, AccountStatus::Disconnected,);
}

#[tokio::test]
async fn tampered_plugin_index_is_rejected() {
    let (_directory, database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    sqlx::query("UPDATE accounts SET plugin_id = ?")
        .bind("org.ucs.other")
        .execute(database.pool())
        .await
        .unwrap();

    assert!(matches!(
        repository.get(account.id).await,
        Err(AccountRepositoryError::InvalidAccount)
    ));
}

#[tokio::test]
async fn wrong_storage_key_is_rejected() {
    let (_directory, database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    let wrong_cipher = StorageCipher::new(StorageKey::generate().unwrap());

    let wrong_repository = AccountRepository::new(database.pool().clone(), wrong_cipher);

    assert!(wrong_repository.get(account.id).await.is_err());
}

#[tokio::test]
async fn sensitive_metadata_is_encrypted() {
    let (_directory, database, repository) = setup().await;

    let account = account();

    repository.insert(&account).await.unwrap();

    let encrypted: Vec<u8> = sqlx::query_scalar("SELECT encrypted_data FROM accounts")
        .fetch_one(database.pool())
        .await
        .unwrap();

    let name = account.display_name.as_bytes();

    assert!(!encrypted.windows(name.len()).any(|window| window == name));
}
