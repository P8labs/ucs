mod account;
mod conversion;
mod resync;
mod validation;

use anyhow::Result;

use tokio::sync::broadcast::{Receiver, error::RecvError};

use ucs_plugin_protocol::v1::plugin_event::Event;
use ucs_runtime::events::RuntimeEvent;

use crate::personal::PersonalService;

pub async fn listen(mut receiver: Receiver<RuntimeEvent>, service: PersonalService) {
    tracing::debug!("Plugin event bridge started");

    loop {
        match receiver.recv().await {
            Ok(event) => {
                handle(&service, event).await;
            }

            Err(RecvError::Lagged(count)) => {
                tracing::warn!(missed_events = count, "Plugin event receiver lagged");

                resync::notify(&service);
            }

            Err(RecvError::Closed) => {
                break;
            }
        }
    }

    tracing::debug!("Plugin event bridge stopped");
}

async fn handle(service: &PersonalService, event: RuntimeEvent) {
    let Some(plugins) = service.plugins() else {
        return;
    };

    let accepted = {
        let manager = plugins.read().await;

        manager.accepts_event(&event)
    };

    if !accepted {
        tracing::debug!(
            plugin_id = %event.plugin_id,
            instance_id = %event.instance_id,
            "Ignoring event from inactive plugin instance"
        );

        return;
    }

    let plugin_id = event.plugin_id;
    let instance_id = event.instance_id;

    let Some(event) = event.event.event else {
        tracing::warn!(
            %plugin_id,
            %instance_id,
            "Empty plugin event"
        );

        return;
    };

    if let Err(error) = dispatch(service, &plugin_id, event).await {
        tracing::warn!(
            %plugin_id,
            %instance_id,
            %error,
            "Plugin event processing failed"
        );
    }
}

async fn dispatch(service: &PersonalService, plugin_id: &str, event: Event) -> Result<()> {
    match event {
        Event::AccountUpdated(event) => {
            let account = event
                .account
                .ok_or_else(|| anyhow::anyhow!("Missing account payload"))?;

            anyhow::ensure!(
                account.plugin_id == plugin_id,
                "Account plugin identity mismatch"
            );

            account::apply_update(
                service,
                plugin_id,
                &account.id,
                account.status,
                account.external_id,
            )
            .await
        }

        Event::AccountStatusChanged(event) => {
            account::apply_update(service, plugin_id, &event.account_id, event.status, None).await
        }

        Event::AuthChallenge(_)
        | Event::AuthChallengeClosed(_)
        | Event::ConversationUpdated(_)
        | Event::ConversationRemoved(_)
        | Event::MessageReceived(_)
        | Event::MessageUpdated(_)
        | Event::MessageDeleted(_)
        | Event::MessageStatusChanged(_) => {
            tracing::debug!(
                %plugin_id,
                "Plugin event handler not implemented"
            );

            Ok(())
        }
    }
}
