use anyhow::{Result, bail, ensure};

use uuid::Uuid;

use ucs_plugin_protocol::v1::{
    Conversation, ConversationId, ConversationKind, ListConversationsRequest,
    host_command::Command, plugin_response::Response,
};

use crate::host::DevHost;

const PAGE_SIZE: u32 = 2;
const MAX_PAGES: usize = 100;

#[derive(Default)]
pub struct ConversationSession {
    conversations: Vec<Conversation>,
}

impl ConversationSession {
    pub async fn refresh(&mut self, host: &DevHost, account_id: Uuid) -> Result<()> {
        self.clear();

        let account_id = account_id.to_string();

        let connection = host.connection()?;

        let mut conversations = Vec::new();

        let mut cursor = None;

        let mut seen_cursors = std::collections::HashSet::new();

        let mut seen_ids = std::collections::HashSet::new();

        for _ in 0..MAX_PAGES {
            let response = connection
                .send_command(Command::ListConversations(ListConversationsRequest {
                    account_id: account_id.clone(),

                    cursor: cursor.clone(),

                    limit: PAGE_SIZE,
                }))
                .await?;

            let Response::ListConversations(page) = response else {
                bail!("Unexpected conversation response");
            };

            ensure!(
                page.conversations.len() <= PAGE_SIZE as usize,
                "Plugin exceeded page size"
            );

            for conversation in page.conversations {
                validate_conversation(&conversation, host.plugin_id(), &account_id)?;

                let id = conversation.id.as_ref().unwrap();

                ensure!(
                    seen_ids.insert(id.external_id.clone()),
                    "Duplicate conversation ID"
                );

                conversations.push(conversation);
            }

            match page.next_cursor {
                Some(next) => {
                    ensure!(
                        !next.is_empty() && next.len() <= 4096,
                        "Invalid pagination cursor"
                    );

                    ensure!(
                        seen_cursors.insert(next.clone()),
                        "Repeated pagination cursor"
                    );

                    cursor = Some(next);
                }

                None => {
                    self.conversations = conversations;

                    return Ok(());
                }
            }
        }

        bail!("Conversation pagination limit exceeded")
    }
}

impl ConversationSession {
    pub fn show(&self) {
        if self.conversations.is_empty() {
            println!("No conversations");
            return;
        }

        for (index, conversation) in self.conversations.iter().enumerate() {
            let kind =
                ConversationKind::try_from(conversation.kind).unwrap_or(ConversationKind::Unknown);

            println!("[{}] {} ({:?})", index + 1, conversation.title, kind,);
        }
    }

    pub fn get(&self, index: usize) -> Result<&ConversationId> {
        let index = index
            .checked_sub(1)
            .ok_or_else(|| anyhow::anyhow!("Invalid conversation index"))?;

        self.conversations
            .get(index)
            .and_then(|conversation| conversation.id.as_ref())
            .ok_or_else(|| anyhow::anyhow!("Conversation not found"))
    }

    pub fn clear(&mut self) {
        self.conversations.clear();
    }
}

fn validate_conversation(
    conversation: &Conversation,
    plugin_id: &str,
    account_id: &str,
) -> Result<()> {
    let id = conversation
        .id
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Missing conversation ID"))?;

    let source = id
        .source
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Missing conversation source"))?;

    ensure!(
        source.plugin_id == plugin_id,
        "Conversation plugin ID mismatch"
    );

    ensure!(
        source.account_id == account_id,
        "Conversation account ID mismatch"
    );

    ensure!(
        !id.external_id.is_empty()
            && id.external_id.len() <= 1024
            && !id.external_id.chars().any(char::is_control),
        "Invalid external conversation ID"
    );

    ensure!(
        !conversation.title.trim().is_empty()
            && conversation.title.len() <= 512
            && !conversation.title.chars().any(char::is_control),
        "Invalid conversation title"
    );

    let kind = ConversationKind::try_from(conversation.kind)?;

    ensure!(
        kind != ConversationKind::Unspecified,
        "Unspecified conversation kind"
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use ucs_plugin_protocol::v1::Source;

    fn sample() -> Conversation {
        Conversation {
            id: Some(ConversationId {
                source: Some(Source {
                    plugin_id: "org.ucs.echo".into(),

                    account_id: "test-account".into(),
                }),

                external_id: "echo-chat".into(),
            }),

            title: "Echo Chat".into(),

            kind: ConversationKind::Direct as i32,

            unread_count: Some(0),

            last_activity: None,
        }
    }

    #[test]
    fn accepts_valid_conversation() {
        assert!(validate_conversation(&sample(), "org.ucs.echo", "test-account",).is_ok());
    }

    #[test]
    fn rejects_wrong_plugin() {
        assert!(validate_conversation(&sample(), "org.ucs.other", "test-account",).is_err());
    }

    #[test]
    fn rejects_wrong_account() {
        assert!(validate_conversation(&sample(), "org.ucs.echo", "other-account",).is_err());
    }

    #[test]
    fn rejects_missing_identity() {
        let mut conversation = sample();

        conversation.id = None;

        assert!(validate_conversation(&conversation, "org.ucs.echo", "test-account",).is_err());
    }

    #[test]
    fn rejects_terminal_control_characters() {
        let mut conversation = sample();

        conversation.title = "\x1b[2JMalicious title".into();

        assert!(validate_conversation(&conversation, "org.ucs.echo", "test-account",).is_err());
    }

    #[test]
    fn selects_conversation_by_index() {
        let session = ConversationSession {
            conversations: vec![sample()],
        };

        assert_eq!(session.get(1).unwrap().external_id, "echo-chat",);

        assert!(session.get(0).is_err());

        assert!(session.get(2).is_err());
    }
}
