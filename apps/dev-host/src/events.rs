use tokio::sync::broadcast::{Receiver, error::RecvError};

use ucs_runtime::events::RuntimeEvent;

use ucs_plugin_protocol::v1::{
    AccountStatus, Message, MessageDirection, message_content::Content, plugin_event::Event,
};

use crate::message::safe_text;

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
        Some(Event::MessageReceived(update)) => {
            if let Some(message) = update.message {
                display_message(&event.plugin_id, message);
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

fn display_message(plugin_id: &str, message: Message) {
    let Some(id) = message.id else {
        return;
    };

    let Some(conversation) = id.conversation else {
        return;
    };

    let Some(source) = conversation.source else {
        return;
    };

    if source.plugin_id != plugin_id {
        return;
    }

    if uuid::Uuid::parse_str(&source.account_id).is_err() {
        return;
    }

    if message.direction != MessageDirection::Incoming as i32 {
        return;
    }

    let Some(content) = message.content else {
        return;
    };

    let sender = message
        .sender
        .and_then(|sender| sender.display_name.or(Some(sender.external_id)))
        .unwrap_or_else(|| "Unknown".into());

    let sender = safe_text(&sender, 128);

    match content.content {
        Some(Content::Text(text)) => {
            println!("\n[INCOMING] {}: {}", sender, safe_text(&text.text, 16_384),);
        }

        _ => {
            println!("\n[INCOMING] Unsupported message");
        }
    }
}
