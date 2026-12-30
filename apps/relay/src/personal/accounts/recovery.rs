use uuid::Uuid;

use ucs_protocol::personal::{AccountOperationOutcome, PersonalEventKind, PersonalResult};

use crate::personal::PersonalService;

use super::lifecycle;

pub async fn recover_plugin(service: &PersonalService, plugin_id: &str, instance_id: Uuid) {
    let candidates = service.accounts().recovery_candidates_for(plugin_id).await;

    tracing::info!(
        %plugin_id,
        %instance_id,
        accounts = candidates.len(),
        "Starting plugin account recovery"
    );

    for (account_id, desired_state) in candidates {
        let Some(plugins) = service.plugins() else {
            return;
        };

        let active = {
            let manager = plugins.read().await;

            manager
                .connection(plugin_id)
                .is_ok_and(|connection| connection.accepts_events_from(instance_id))
        };

        if !active {
            tracing::debug!(
                %plugin_id,
                %instance_id,
                "Recovery interrupted by instance change"
            );

            return;
        }

        let result =
            lifecycle::execute_recovery(service, account_id, desired_state, instance_id).await;

        match result {
            PersonalResult::AccountOperationCompleted {
                outcome: AccountOperationOutcome::Accepted,
                ..
            } => {
                tracing::info!(
                    %account_id,
                    %plugin_id,
                    "Account restoration accepted"
                );
            }

            PersonalResult::AccountRemoved { .. } => {
                if let Err(error) = service
                    .events()
                    .publish(PersonalEventKind::AccountRemoved { account_id })
                {
                    tracing::warn!(
                        %account_id,
                        %error,
                        "Failed to publish account removal"
                    );
                }

                tracing::info!(
                    %account_id,
                    %plugin_id,
                    "Pending account removal completed"
                );
            }

            _ => {
                tracing::warn!(
                    %account_id,
                    %plugin_id,
                    "Account recovery incomplete"
                );
            }
        }
    }

    tracing::info!(
        %plugin_id,
        %instance_id,
        "Plugin account recovery completed"
    );
}
