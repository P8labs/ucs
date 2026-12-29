use ucs_plugin_protocol::v1::{
    Account, AccountStatus, AccountStatusChanged, AccountUpdated, Conversation,
    ConversationUpdated, Message, MessageReceived, PluginEvent, plugin_event::Event,
};

pub fn account_updated(account: Account) -> PluginEvent {
    PluginEvent {
        event: Some(Event::AccountUpdated(AccountUpdated {
            account: Some(account),
        })),
    }
}

pub fn account_status_changed(
    account_id: impl Into<String>,
    status: AccountStatus,
    reason: Option<String>,
) -> PluginEvent {
    PluginEvent {
        event: Some(Event::AccountStatusChanged(AccountStatusChanged {
            account_id: account_id.into(),
            status: status as i32,
            reason,
        })),
    }
}

pub fn conversation_updated(conversation: Conversation) -> PluginEvent {
    PluginEvent {
        event: Some(Event::ConversationUpdated(ConversationUpdated {
            conversation: Some(conversation),
        })),
    }
}

pub fn message_received(message: Message) -> PluginEvent {
    PluginEvent {
        event: Some(Event::MessageReceived(MessageReceived {
            message: Some(message),
        })),
    }
}
