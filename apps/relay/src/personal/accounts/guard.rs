use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use uuid::Uuid;

use super::error::{AccountError, AccountResult};

#[derive(Debug, Clone, Default)]
pub(super) struct OperationRegistry {
    active: Arc<Mutex<HashSet<Uuid>>>,
}

#[derive(Debug)]
pub struct AccountOperationGuard {
    account_id: Uuid,
    active: Arc<Mutex<HashSet<Uuid>>>,
}

impl OperationRegistry {
    pub(super) fn acquire(&self, account_id: Uuid) -> AccountResult<AccountOperationGuard> {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        if !active.insert(account_id) {
            return Err(AccountError::Busy);
        }

        Ok(AccountOperationGuard {
            account_id,
            active: Arc::clone(&self.active),
        })
    }
}

impl Drop for AccountOperationGuard {
    fn drop(&mut self) {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        active.remove(&self.account_id);
    }
}
