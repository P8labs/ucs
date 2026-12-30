use ucs_protocol::personal::{PersonalErrorCode, PersonalResult};

use uuid::Uuid;

use crate::personal::PersonalService;

use super::mapping::operation_error;

#[cfg(target_os = "linux")]
use {
    super::{mapping::account_error, operations::resolve_plugin},
    ucs_models::AccountStatus,
    ucs_plugin_protocol::v1::{
        DisconnectAccountRequest, RemoveAccountRequest, RestoreAccountRequest,
        host_command::Command, plugin_response::Response,
    },
    ucs_protocol::personal::AccountOperationOutcome,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleOperation {
    Restore,
    Disconnect,
    Remove,
}

pub async fn execute(
    service: &PersonalService,
    account_id: Uuid,
    operation: LifecycleOperation,
) -> PersonalResult {
    if account_id.is_nil() {
        return *operation_error(
            PersonalErrorCode::InvalidArgument,
            "Invalid account identifier",
        );
    }

    #[cfg(target_os = "linux")]
    {
        execute_linux(service, account_id, operation).await
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (service, operation);

        operation_error(
            PersonalErrorCode::PluginUnavailable,
            "Plugin runtime requires Linux",
        )
    }
}

#[cfg(target_os = "linux")]
fn build_command(account_id: Uuid, operation: LifecycleOperation) -> Command {
    let account_id = account_id.to_string();

    match operation {
        LifecycleOperation::Restore => {
            Command::RestoreAccount(RestoreAccountRequest { account_id })
        }

        LifecycleOperation::Disconnect => {
            Command::DisconnectAccount(DisconnectAccountRequest { account_id })
        }

        LifecycleOperation::Remove => Command::RemoveAccount(RemoveAccountRequest { account_id }),
    }
}

#[cfg(target_os = "linux")]
fn classify_response(
    operation: LifecycleOperation,
    account_id: Uuid,
    response: Response,
) -> AccountOperationOutcome {
    let response = match (operation, response) {
        (LifecycleOperation::Restore, Response::RestoreAccount(response)) => response,

        (LifecycleOperation::Disconnect, Response::DisconnectAccount(response)) => response,

        (LifecycleOperation::Remove, Response::RemoveAccount(response)) => response,

        _ => return AccountOperationOutcome::Unknown,
    };

    if response.account_id != account_id.to_string() {
        return AccountOperationOutcome::Unknown;
    }

    if response.accepted {
        AccountOperationOutcome::Accepted
    } else {
        AccountOperationOutcome::Rejected
    }
}

#[cfg(target_os = "linux")]
async fn execute_linux(
    service: &PersonalService,
    account_id: Uuid,
    operation: LifecycleOperation,
) -> PersonalResult {
    let accounts = service.accounts();

    let _operation_guard = match accounts.begin_operation(account_id).await {
        Ok(guard) => guard,

        Err(error) => return account_error(error),
    };

    let account = match accounts.get(account_id).await {
        Ok(account) => account,

        Err(error) => return account_error(error),
    };

    let (connection, _) = match resolve_plugin(service, &account.plugin_id).await {
        Ok(resolved) => resolved,

        Err(error) => return *error,
    };

    tracing::info!(
        account_id = %account_id,
        plugin_id = %account.plugin_id,
        operation = ?operation,
        "Executing account lifecycle operation"
    );

    let command = build_command(account_id, operation);

    let outcome = match connection.send_command(command).await {
        Ok(response) => classify_response(operation, account_id, response),

        Err(_) => AccountOperationOutcome::Unknown,
    };

    tracing::info!(
        account_id = %account_id,
        plugin_id = %account.plugin_id,
        operation = ?operation,
        outcome = ?outcome,
        "Account lifecycle command completed"
    );

    if operation == LifecycleOperation::Remove && outcome == AccountOperationOutcome::Accepted {
        return match accounts.remove(&account.plugin_id, account_id).await {
            Ok(_) => PersonalResult::AccountRemoved { account_id },

            Err(error) => account_error(error),
        };
    }

    if operation == LifecycleOperation::Restore
        && outcome == AccountOperationOutcome::Accepted
        && let Err(error) = accounts
            .update_status(&account.plugin_id, account_id, AccountStatus::Connecting)
            .await
    {
        return account_error(error);
    }

    let account = match accounts.get(account_id).await {
        Ok(account) => account,

        Err(error) => return account_error(error),
    };

    PersonalResult::AccountOperationCompleted { account, outcome }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    use ucs_plugin_protocol::v1::AccountOperationResponse;

    #[test]
    fn accepts_matching_response() {
        let account_id = Uuid::new_v4();

        let response = Response::RestoreAccount(AccountOperationResponse {
            account_id: account_id.to_string(),
            accepted: true,
            error_message: None,
        });

        assert_eq!(
            classify_response(LifecycleOperation::Restore, account_id, response,),
            AccountOperationOutcome::Accepted,
        );
    }

    #[test]
    fn handles_explicit_rejection() {
        let account_id = Uuid::new_v4();

        let response = Response::RemoveAccount(AccountOperationResponse {
            account_id: account_id.to_string(),
            accepted: false,
            error_message: Some("Removal rejected".to_owned()),
        });

        assert_eq!(
            classify_response(LifecycleOperation::Remove, account_id, response,),
            AccountOperationOutcome::Rejected,
        );
    }

    #[test]
    fn rejects_mismatched_account_identifier() {
        let account_id = Uuid::new_v4();

        let response = Response::DisconnectAccount(AccountOperationResponse {
            account_id: Uuid::new_v4().to_string(),
            accepted: true,
            error_message: None,
        });

        assert_eq!(
            classify_response(LifecycleOperation::Disconnect, account_id, response,),
            AccountOperationOutcome::Unknown,
        );
    }

    #[test]
    fn rejects_unexpected_response_type() {
        let account_id = Uuid::new_v4();

        let response = Response::RestoreAccount(AccountOperationResponse {
            account_id: account_id.to_string(),
            accepted: true,
            error_message: None,
        });

        assert_eq!(
            classify_response(LifecycleOperation::Remove, account_id, response,),
            AccountOperationOutcome::Unknown,
        );
    }
}
