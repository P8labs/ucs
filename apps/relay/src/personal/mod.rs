mod accounts;
mod authorization;
mod events;
mod plugins;
mod service;
mod subscription;
#[cfg(test)]
mod tests;

pub use events::PersonalEventHub;
pub use service::PersonalService;
pub use subscription::PersonalSubscription;

use ucs_protocol::personal::{
    PersonalErrorCode, PersonalOperation, PersonalRequest, PersonalResponse, PersonalResult,
};

use crate::security::{AccessControl, ClientRole};

pub async fn dispatch(
    access: &AccessControl,
    role: ClientRole,
    request: PersonalRequest,
    service: &PersonalService,
    subscription: &mut PersonalSubscription,
) -> PersonalResponse {
    if let Err(response) = authorization::authorize_request(access, role, &request) {
        return *response;
    }

    let result = match request.operation {
        PersonalOperation::ListPlugins => plugins::list(service).await,
        PersonalOperation::ListAccounts => {
            let accounts = service.accounts().list().await;
            PersonalResult::Accounts { accounts }
        }

        PersonalOperation::SubscribeEvents => {
            subscription.subscribe(service.events());

            PersonalResult::Subscribed
        }
        PersonalOperation::RestoreAccount { account_id } => {
            accounts::execute_lifecycle(service, account_id, accounts::LifecycleOperation::Restore)
                .await
        }

        PersonalOperation::DisconnectAccount { account_id } => {
            accounts::execute_lifecycle(
                service,
                account_id,
                accounts::LifecycleOperation::Disconnect,
            )
            .await
        }

        PersonalOperation::RemoveAccount { account_id } => {
            accounts::execute_lifecycle(service, account_id, accounts::LifecycleOperation::Remove)
                .await
        }
        PersonalOperation::AddAccount {
            plugin_id,
            display_name,
        } => accounts::add_account(service, &plugin_id, &display_name).await,
        PersonalOperation::UnsubscribeEvents => {
            subscription.unsubscribe();

            PersonalResult::Unsubscribed
        }

        _ => PersonalResult::Error {
            code: PersonalErrorCode::UnsupportedOperation,
            message: "Personal operation not implemented".to_owned(),
        },
    };

    PersonalResponse {
        request_id: request.request_id,
        result,
    }
}
