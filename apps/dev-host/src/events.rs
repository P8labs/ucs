use tokio::sync::broadcast::{Receiver, error::RecvError};

use ucs_runtime::events::RuntimeEvent;

use ucs_plugin_protocol::v1::{AccountStatus, plugin_event::Event};

pub async fn listen(mut receiver: Receiver<RuntimeEvent>) {
    loop {
        match receiver.recv().await {
            Ok(event) => display(event),

            Err(RecvError::Lagged(count)) => {
                eprintln!("[EVENTS] Missed {count} events");
            }

            Err(RecvError::Closed) => break,
        }
    }
}

fn display(event: RuntimeEvent) {
    match event.event.event {
        Some(Event::AccountUpdated(update)) => {
            if let Some(account) = update.account {
                println!("\n[ACCOUNT] {} ({})", account.display_name, account.id,);
            }
        }
        Some(Event::ConversationUpdated(update)) => {
            if let Some(conversation) = update.conversation {
                let title: String = conversation
                    .title
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(128)
                    .collect();

                println!("\n[CONVERSATION] {title}");
            }
        }
        Some(Event::AccountStatusChanged(update)) => {
            let status =
                AccountStatus::try_from(update.status).unwrap_or(AccountStatus::Unspecified);

            println!("\n[ACCOUNT STATUS] {}: {:?}", update.account_id, status,);
        }

        _ => {}
    }
}
