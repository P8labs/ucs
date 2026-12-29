use std::collections::HashMap;

use uuid::Uuid;

use ucs_plugin_protocol::v1::{Account, AccountStatus, Capability};

use crate::config::PLUGIN_ID;

#[derive(Debug, Default)]
pub struct AccountManager {
    accounts: HashMap<Uuid, Account>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountError {
    InvalidId,
    InvalidDisplayName,
    AlreadyExists,
    NotFound,
}

impl AccountError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidId => "Invalid account ID",
            Self::InvalidDisplayName => "Invalid account display name",
            Self::AlreadyExists => "Account already exists",
            Self::NotFound => "Account not found",
        }
    }
}

impl AccountManager {
    pub fn connect(
        &mut self,
        account_id: &str,
        display_name: &str,
    ) -> Result<Account, AccountError> {
        let id = parse_id(account_id)?;

        let display_name = display_name.trim();

        if display_name.is_empty()
            || display_name.len() > 128
            || display_name.chars().any(char::is_control)
        {
            return Err(AccountError::InvalidDisplayName);
        }

        if self.accounts.contains_key(&id) {
            return Err(AccountError::AlreadyExists);
        }

        let account = Account {
            id: id.to_string(),
            plugin_id: PLUGIN_ID.into(),
            display_name: display_name.into(),

            external_id: Some(format!("echo:{id}")),

            status: AccountStatus::Connected as i32,

            capabilities: vec![
                Capability::SendText as i32,
                Capability::ReceiveText as i32,
                Capability::ListConversations as i32,
            ],
        };

        self.accounts.insert(id, account.clone());

        Ok(account)
    }
}

impl AccountManager {
    pub fn restore(&mut self, account_id: &str) -> Result<Account, AccountError> {
        self.set_status(account_id, AccountStatus::Connected)
    }

    pub fn disconnect(&mut self, account_id: &str) -> Result<Account, AccountError> {
        self.set_status(account_id, AccountStatus::Disconnected)
    }

    pub fn remove(&mut self, account_id: &str) -> Result<Account, AccountError> {
        let id = parse_id(account_id)?;

        self.accounts.remove(&id).ok_or(AccountError::NotFound)
    }

    pub fn get(&self, account_id: &str) -> Result<&Account, AccountError> {
        let id = parse_id(account_id)?;

        self.accounts.get(&id).ok_or(AccountError::NotFound)
    }

    pub fn is_connected(&self, account_id: &str) -> bool {
        self.get(account_id)
            .is_ok_and(|account| account.status == AccountStatus::Connected as i32)
    }

    fn set_status(
        &mut self,
        account_id: &str,
        status: AccountStatus,
    ) -> Result<Account, AccountError> {
        let id = parse_id(account_id)?;

        let account = self.accounts.get_mut(&id).ok_or(AccountError::NotFound)?;

        account.status = status as i32;

        Ok(account.clone())
    }
}

fn parse_id(value: &str) -> Result<Uuid, AccountError> {
    let id = Uuid::parse_str(value).map_err(|_| AccountError::InvalidId)?;

    if id.is_nil() || id.to_string() != value {
        return Err(AccountError::InvalidId);
    }

    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account_id() -> String {
        Uuid::new_v4().to_string()
    }

    #[test]
    fn creates_connected_account() {
        let mut manager = AccountManager::default();
        let id = account_id();

        let account = manager.connect(&id, "Echo").unwrap();

        assert_eq!(account.id, id);
        assert_eq!(account.plugin_id, PLUGIN_ID);
        assert!(manager.is_connected(&id));
    }

    #[test]
    fn rejects_duplicate_account() {
        let mut manager = AccountManager::default();
        let id = account_id();

        manager.connect(&id, "Echo").unwrap();

        assert_eq!(
            manager.connect(&id, "Echo"),
            Err(AccountError::AlreadyExists),
        );
    }

    #[test]
    fn rejects_invalid_account_id() {
        let mut manager = AccountManager::default();

        assert_eq!(
            manager.connect("invalid", "Echo"),
            Err(AccountError::InvalidId),
        );
    }

    #[test]
    fn rejects_empty_display_name() {
        let mut manager = AccountManager::default();

        assert_eq!(
            manager.connect(&account_id(), " "),
            Err(AccountError::InvalidDisplayName),
        );
    }

    #[test]
    fn disconnects_account() {
        let mut manager = AccountManager::default();
        let id = account_id();

        manager.connect(&id, "Echo").unwrap();
        manager.disconnect(&id).unwrap();

        assert!(!manager.is_connected(&id));
        assert!(manager.get(&id).is_ok());
    }

    #[test]
    fn restores_disconnected_account() {
        let mut manager = AccountManager::default();
        let id = account_id();

        manager.connect(&id, "Echo").unwrap();
        manager.disconnect(&id).unwrap();
        manager.restore(&id).unwrap();

        assert!(manager.is_connected(&id));
    }

    #[test]
    fn removes_account() {
        let mut manager = AccountManager::default();
        let id = account_id();

        manager.connect(&id, "Echo").unwrap();
        manager.remove(&id).unwrap();

        assert_eq!(manager.get(&id), Err(AccountError::NotFound),);
    }

    #[test]
    fn rejects_unknown_account() {
        let mut manager = AccountManager::default();

        assert_eq!(manager.restore(&account_id()), Err(AccountError::NotFound),);
    }

    #[test]
    fn manages_multiple_accounts() {
        let mut manager = AccountManager::default();

        let first = account_id();
        let second = account_id();

        manager.connect(&first, "First").unwrap();
        manager.connect(&second, "Second").unwrap();

        manager.disconnect(&first).unwrap();

        assert!(!manager.is_connected(&first));
        assert!(manager.is_connected(&second));
    }
}
