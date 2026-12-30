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
    ucs_storage::accounts::DesiredState,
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
        execute_linux(service, account_id, operation, None).await
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (service, operation);

        *operation_error(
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
    recovery: Option<(DesiredState, Uuid)>,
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

    let desired_state = match operation {
        LifecycleOperation::Restore => DesiredState::Connected,

        LifecycleOperation::Disconnect => DesiredState::Disconnected,

        LifecycleOperation::Remove => DesiredState::Removing,
    };

    if let Some((expected, _)) = recovery {
        let current = match accounts.desired_state(account_id).await {
            Ok(state) => state,
            Err(error) => return account_error(error),
        };

        if current != expected {
            return *operation_error(
                PersonalErrorCode::AccountBusy,
                "Account recovery intent is outdated",
            );
        }
    } else if let Err(error) = accounts
        .set_desired_state(&account.plugin_id, account_id, desired_state)
        .await
    {
        return account_error(error);
    }

    if let Err(error) = accounts
        .set_desired_state(&account.plugin_id, account_id, desired_state)
        .await
    {
        return account_error(error);
    }

    let (connection, _) = match resolve_plugin(service, &account.plugin_id).await {
        Ok(resolved) => resolved,
        Err(error) => return *error,
    };

    if let Some((_, instance_id)) = recovery
        && !connection.accepts_events_from(instance_id)
    {
        return *operation_error(
            PersonalErrorCode::PluginUnavailable,
            "Plugin instance changed during recovery",
        );
    }

    // Set Connecting before IPC so a subsequent plugin event
    // can report the actual connection state.
    if operation == LifecycleOperation::Restore
        && let Err(error) = accounts
            .update_status(&account.plugin_id, account_id, AccountStatus::Connecting)
            .await
    {
        return account_error(error);
    }

    tracing::info!(
        %account_id,
        plugin_id = %account.plugin_id,
        ?operation,
        "Executing account lifecycle operation"
    );

    let command = build_command(account_id, operation);

    let outcome = match connection.send_command(command).await {
        Ok(response) => classify_response(operation, account_id, response),

        Err(_) => AccountOperationOutcome::Unknown,
    };

    tracing::info!(
        %account_id,
        plugin_id = %account.plugin_id,
        ?operation,
        ?outcome,
        "Account lifecycle command completed"
    );

    // Delete persistent metadata only after the plugin
    // confirms successful account removal.
    if operation == LifecycleOperation::Remove && outcome == AccountOperationOutcome::Accepted {
        return match accounts.remove(&account.plugin_id, account_id).await {
            Ok(_) => PersonalResult::AccountRemoved { account_id },

            Err(error) => account_error(error),
        };
    }

    // An explicitly rejected restore must not leave
    // the account stuck in Connecting.
    if operation == LifecycleOperation::Restore && outcome == AccountOperationOutcome::Rejected {
        match accounts
            .update_status_if(
                &account.plugin_id,
                account_id,
                AccountStatus::Connecting,
                AccountStatus::Error,
            )
            .await
        {
            Ok(Some(updated)) => {
                if let Err(error) = service
                    .events()
                    .publish_model(ucs_models::Event::AccountUpdated(updated))
                {
                    tracing::warn!(
                        %account_id,
                        %error,
                        "Failed to publish account status"
                    );
                }
            }

            Ok(None) => {}

            Err(error) => return account_error(error),
        }
    }

    let account = match accounts.get(account_id).await {
        Ok(account) => account,
        Err(error) => return account_error(error),
    };

    PersonalResult::AccountOperationCompleted { account, outcome }
}

#[cfg(target_os = "linux")]
pub(super) async fn execute_recovery(
    service: &PersonalService,
    account_id: Uuid,
    desired_state: DesiredState,
    instance_id: Uuid,
) -> PersonalResult {
    let operation = match desired_state {
        DesiredState::Connected => LifecycleOperation::Restore,

        DesiredState::Removing => LifecycleOperation::Remove,

        DesiredState::Disconnected => {
            return *operation_error(
                PersonalErrorCode::InvalidArgument,
                "Account does not require recovery",
            );
        }
    };

    execute_linux(
        service,
        account_id,
        operation,
        Some((desired_state, instance_id)),
    )
    .await
}
