use anyhow::{Result, bail};

use ucs_models::AccountStatus;
use ucs_plugin_protocol::v1::AccountStatus as ProtoAccountStatus;

pub(super) fn account_status(value: i32) -> Result<AccountStatus> {
    let status = ProtoAccountStatus::try_from(value)?;

    match status {
        ProtoAccountStatus::Disconnected => Ok(AccountStatus::Disconnected),

        ProtoAccountStatus::Connecting => Ok(AccountStatus::Connecting),

        ProtoAccountStatus::AuthenticationRequired => Ok(AccountStatus::AuthenticationRequired),

        ProtoAccountStatus::Connected => Ok(AccountStatus::Connected),

        ProtoAccountStatus::Reconnecting => Ok(AccountStatus::Reconnecting),

        ProtoAccountStatus::Error => Ok(AccountStatus::Error),

        ProtoAccountStatus::Unspecified => {
            bail!("Unspecified account status")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_connected_status() {
        assert_eq!(
            account_status(ProtoAccountStatus::Connected as i32).unwrap(),
            AccountStatus::Connected
        );
    }

    #[test]
    fn rejects_unspecified_status() {
        assert!(account_status(0).is_err());
    }

    #[test]
    fn rejects_unknown_status() {
        assert!(account_status(999).is_err());
    }
}
