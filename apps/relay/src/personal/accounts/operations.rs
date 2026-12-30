use ucs_protocol::personal::{PersonalErrorCode, PersonalResult};

use super::{
    mapping::operation_error,
    validation::{normalize_display_name, validate_plugin_id},
};

use crate::personal::PersonalService;

#[cfg(target_os = "linux")]
use {
    super::mapping::account_error,
    ucs_models::{AccountStatus, Capability},
    ucs_plugin_protocol::v1::{
        ConnectAccountRequest, host_command::Command, plugin_response::Response,
    },
    ucs_protocol::personal::{AccountOperationOutcome, PluginState},
    ucs_runtime::connection::PluginConnectionService,
};

#[cfg(target_os = "linux")]
pub(super) async fn resolve_plugin(
    service: &PersonalService,
    plugin_id: &str,
) -> Result<(PluginConnectionService, Vec<Capability>), Box<PersonalResult>> {
    let manager = service.plugins().ok_or_else(|| {
        operation_error(
            PersonalErrorCode::PluginUnavailable,
            "Plugin runtime is unavailable",
        )
    })?;

    let manager = manager.read().await;

    let plugin = manager
        .list()
        .into_iter()
        .find(|plugin| plugin.id == plugin_id)
        .ok_or_else(|| operation_error(PersonalErrorCode::NotFound, "Plugin not found"))?;

    if plugin.state != PluginState::Running {
        return Err(operation_error(
            PersonalErrorCode::PluginUnavailable,
            "Plugin is not running",
        ));
    }

    let connection = manager.connection(plugin_id).map_err(|_| {
        operation_error(
            PersonalErrorCode::PluginUnavailable,
            "Plugin connection is unavailable",
        )
    })?;

    let capabilities = connection.effective_capabilities().into_iter().collect();

    Ok((connection, capabilities))
}

pub async fn add_account(
    service: &PersonalService,
    plugin_id: &str,
    display_name: &str,
) -> PersonalResult {
    if validate_plugin_id(plugin_id).is_err() {
        return *operation_error(
            PersonalErrorCode::InvalidArgument,
            "Invalid plugin identifier",
        );
    }

    let display_name = match normalize_display_name(display_name) {
        Ok(name) => name,

        Err(_) => {
            return *operation_error(
                PersonalErrorCode::InvalidArgument,
                "Invalid account display name",
            );
        }
    };

    #[cfg(target_os = "linux")]
    {
        connect_account(service, plugin_id, &display_name).await
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (service, display_name);

        operation_error(
            PersonalErrorCode::PluginUnavailable,
            "Plugin runtime requires Linux",
        )
    }
}

#[cfg(target_os = "linux")]
async fn connect_account(
    service: &PersonalService,
    plugin_id: &str,
    display_name: &str,
) -> PersonalResult {
    let (connection, capabilities) = match resolve_plugin(service, plugin_id).await {
        Ok(resolved) => resolved,

        Err(error) => return *error,
    };

    let accounts = service.accounts();

    let account = match accounts.create(plugin_id, display_name, capabilities).await {
        Ok(account) => account,

        Err(error) => return account_error(error),
    };

    let _operation_guard = match accounts.begin_operation(account.id).await {
        Ok(guard) => guard,
        Err(error) => return account_error(error),
    };

    let account = match accounts
        .update_status(plugin_id, account.id, AccountStatus::Connecting)
        .await
    {
        Ok(account) => account,

        Err(error) => return account_error(error),
    };

    tracing::info!(
        account_id = %account.id,
        plugin_id = %plugin_id,
        "Connecting external account"
    );

    let command = Command::ConnectAccount(ConnectAccountRequest {
        account_id: account.id.to_string(),
        display_name: account.display_name.clone(),
    });

    let response = connection.send_command(command).await;

    let outcome = match response {
        Ok(Response::ConnectAccount(response)) if response.account_id == account.id.to_string() => {
            if response.accepted {
                AccountOperationOutcome::Accepted
            } else {
                AccountOperationOutcome::Rejected
            }
        }

        Ok(_) => {
            tracing::warn!(
                account_id = %account.id,
                plugin_id = %plugin_id,
                "Invalid account connection response"
            );

            AccountOperationOutcome::Unknown
        }

        Err(_) => {
            tracing::warn!(
                account_id = %account.id,
                plugin_id = %plugin_id,
                "Account connection outcome unknown"
            );

            AccountOperationOutcome::Unknown
        }
    };

    if outcome == AccountOperationOutcome::Rejected {
        match accounts
            .update_status_if(
                plugin_id,
                account.id,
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
                        account_id = %account.id,
                        %error,
                        "Failed to publish account status"
                    );
                }
            }

            Ok(None) => {}

            Err(error) => return account_error(error),
        }
    }

    let account = match accounts.get(account.id).await {
        Ok(account) => account,

        Err(error) => return account_error(error),
    };

    tracing::info!(
        account_id = %account.id,
        plugin_id = %plugin_id,
        outcome = ?outcome,
        "Account connection request completed"
    );

    PersonalResult::AccountAdded { account, outcome }
}
