use tokio::sync::broadcast::{Receiver, error::RecvError};

use ucs_runtime::events::RuntimeEvent;

use ucs_plugin_protocol::v1::plugin_event::Event;

pub async fn listen(mut receiver: Receiver<RuntimeEvent>) {
    loop {
        match receiver.recv().await {
            Ok(event) => handle(event),

            Err(RecvError::Lagged(count)) => {
                tracing::warn!(missed_events = count, "Plugin event receiver lagged");
            }

            Err(RecvError::Closed) => {
                break;
            }
        }
    }
}

fn handle(event: RuntimeEvent) {
    let kind = match event.event.event {
        Some(Event::AccountUpdated(_)) => "account_updated",

        Some(Event::AccountStatusChanged(_)) => "account_status_changed",

        Some(Event::AuthChallenge(_)) => "auth_challenge",

        Some(Event::AuthChallengeClosed(_)) => "auth_challenge_closed",

        Some(Event::ConversationUpdated(_)) => "conversation_updated",

        Some(Event::ConversationRemoved(_)) => "conversation_removed",

        Some(Event::MessageReceived(_)) => "message_received",

        Some(Event::MessageUpdated(_)) => "message_updated",

        Some(Event::MessageDeleted(_)) => "message_deleted",

        Some(Event::MessageStatusChanged(_)) => "message_status_changed",

        None => {
            tracing::warn!(
                plugin_id = %event.plugin_id,
                "Empty plugin event"
            );

            return;
        }
    };

    tracing::debug!(
        plugin_id = %event.plugin_id,
        instance_id = %event.instance_id,
        event_kind = kind,
        "Plugin event received"
    );
}
