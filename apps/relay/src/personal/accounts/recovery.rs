use ucs_storage::accounts::DesiredState;

use ucs_protocol::personal::{AccountOperationOutcome, PersonalResult};

use crate::personal::PersonalService;

use super::lifecycle::{self, LifecycleOperation};

pub async fn recover(service: &PersonalService) {
    let candidates = service.accounts().recovery_candidates().await;

    tracing::info!(accounts = candidates.len(), "Starting account recovery");

    for (account_id, desired_state) in candidates {
        let operation = match desired_state {
            DesiredState::Connected => LifecycleOperation::Restore,

            DesiredState::Removing => LifecycleOperation::Remove,

            DesiredState::Disconnected => continue,
        };

        let result = lifecycle::execute(service, account_id, operation).await;

        match result {
            PersonalResult::AccountOperationCompleted {
                outcome: AccountOperationOutcome::Accepted,
                ..
            } => {
                tracing::info!(
                    %account_id,
                    "Account restoration accepted"
                );
            }

            PersonalResult::AccountRemoved { .. } => {
                tracing::info!(
                    %account_id,
                    "Pending account removal completed"
                );
            }

            _ => {
                tracing::warn!(
                    %account_id,
                    ?operation,
                    "Account recovery incomplete"
                );
            }
        }
    }

    tracing::info!("Account recovery pass completed");
}
