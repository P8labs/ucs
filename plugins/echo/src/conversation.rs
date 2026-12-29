use ucs_plugin_protocol::{
    MAX_HISTORY_LIMIT,
    v1::{
        Conversation, ConversationId, ConversationKind, ErrorCode, ListConversationsRequest,
        ListConversationsResponse, Source,
    },
};

use crate::{account::AccountManager, config::PLUGIN_ID};

pub const ECHO_CHAT: &str = "echo-chat";
pub const ECHO_NOTES: &str = "echo-notes";
pub const ECHO_GROUP: &str = "echo-group";

const DEFAULT_PAGE_SIZE: u32 = 20;

const CONVERSATIONS: [(&str, &str, ConversationKind); 3] = [
    (ECHO_CHAT, "Echo Chat", ConversationKind::Direct),
    (ECHO_NOTES, "Personal Notes", ConversationKind::Direct),
    (ECHO_GROUP, "Echo Group", ConversationKind::Group),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationError {
    AccountNotFound,
    AccountOffline,
    InvalidLimit,
    InvalidCursor,
}

impl ConversationError {
    pub fn code(self) -> ErrorCode {
        match self {
            Self::AccountNotFound => ErrorCode::NotFound,

            Self::AccountOffline => ErrorCode::AccountOffline,

            Self::InvalidLimit | Self::InvalidCursor => ErrorCode::InvalidArgument,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::AccountNotFound => "Account not found",

            Self::AccountOffline => "Account is disconnected",

            Self::InvalidLimit => "Invalid page limit",

            Self::InvalidCursor => "Invalid conversation cursor",
        }
    }
}

pub fn conversations(account_id: &str) -> Vec<Conversation> {
    CONVERSATIONS
        .iter()
        .map(|(id, title, kind)| Conversation {
            id: Some(ConversationId {
                source: Some(Source {
                    plugin_id: PLUGIN_ID.into(),
                    account_id: account_id.into(),
                }),

                external_id: (*id).into(),
            }),

            title: (*title).into(),

            kind: *kind as i32,

            unread_count: Some(0),

            last_activity: None,
        })
        .collect()
}

pub fn list(
    accounts: &AccountManager,
    request: ListConversationsRequest,
) -> Result<ListConversationsResponse, ConversationError> {
    accounts
        .get(&request.account_id)
        .map_err(|_| ConversationError::AccountNotFound)?;

    if !accounts.is_connected(&request.account_id) {
        return Err(ConversationError::AccountOffline);
    }

    let limit = match request.limit {
        0 => DEFAULT_PAGE_SIZE,

        value if value <= MAX_HISTORY_LIMIT => value,

        _ => {
            return Err(ConversationError::InvalidLimit);
        }
    } as usize;

    let all = conversations(&request.account_id);

    let offset = match request.cursor {
        Some(cursor) => decode_cursor(&request.account_id, &cursor, all.len())?,

        None => 0,
    };

    let end = (offset + limit).min(all.len());

    let page = all[offset..end].to_vec();

    let next_cursor = if end < all.len() {
        Some(encode_cursor(&request.account_id, end))
    } else {
        None
    };

    Ok(ListConversationsResponse {
        conversations: page,
        next_cursor,
    })
}

fn encode_cursor(account_id: &str, offset: usize) -> String {
    format!("v1:{account_id}:{offset}")
}

fn decode_cursor(account_id: &str, cursor: &str, total: usize) -> Result<usize, ConversationError> {
    let mut parts = cursor.split(':');

    if parts.next() != Some("v1") || parts.next() != Some(account_id) {
        return Err(ConversationError::InvalidCursor);
    }

    let offset = parts
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or(ConversationError::InvalidCursor)?;

    if parts.next().is_some() || offset == 0 || offset >= total {
        return Err(ConversationError::InvalidCursor);
    }

    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    use uuid::Uuid;

    fn setup() -> (AccountManager, String) {
        let mut accounts = AccountManager::default();

        let id = Uuid::new_v4().to_string();

        accounts.connect(&id, "Echo").unwrap();

        (accounts, id)
    }

    fn request(id: &str, limit: u32, cursor: Option<String>) -> ListConversationsRequest {
        ListConversationsRequest {
            account_id: id.into(),
            limit,
            cursor,
        }
    }

    #[test]
    fn lists_all_conversations() {
        let (accounts, id) = setup();

        let response = list(&accounts, request(&id, 10, None)).unwrap();

        assert_eq!(response.conversations.len(), 3,);

        assert!(response.next_cursor.is_none());
    }

    #[test]
    fn uses_default_page_size() {
        let (accounts, id) = setup();

        let response = list(&accounts, request(&id, 0, None)).unwrap();

        assert_eq!(response.conversations.len(), 3,);
    }

    #[test]
    fn scopes_conversations_to_account() {
        let (accounts, id) = setup();

        let response = list(&accounts, request(&id, 10, None)).unwrap();

        for conversation in response.conversations {
            let source = conversation.id.unwrap().source.unwrap();

            assert_eq!(source.plugin_id, PLUGIN_ID,);

            assert_eq!(source.account_id, id);
        }
    }

    #[test]
    fn paginates_conversations() {
        let (accounts, id) = setup();

        let first = list(&accounts, request(&id, 2, None)).unwrap();

        assert_eq!(first.conversations.len(), 2,);

        assert!(first.next_cursor.is_some());

        let second = list(&accounts, request(&id, 2, first.next_cursor)).unwrap();

        assert_eq!(second.conversations.len(), 1,);

        assert!(second.next_cursor.is_none());

        assert_eq!(second.conversations[0].title, "Echo Group",);
    }

    #[test]
    fn rejects_unknown_account() {
        let (accounts, _) = setup();

        let unknown = Uuid::new_v4().to_string();

        assert_eq!(
            list(&accounts, request(&unknown, 10, None),),
            Err(ConversationError::AccountNotFound),
        );
    }

    #[test]
    fn rejects_disconnected_account() {
        let (mut accounts, id) = setup();

        accounts.disconnect(&id).unwrap();

        assert_eq!(
            list(&accounts, request(&id, 10, None),),
            Err(ConversationError::AccountOffline),
        );
    }

    #[test]
    fn rejects_excessive_limit() {
        let (accounts, id) = setup();

        assert_eq!(
            list(&accounts, request(&id, MAX_HISTORY_LIMIT + 1, None,),),
            Err(ConversationError::InvalidLimit),
        );
    }

    #[test]
    fn rejects_invalid_cursor() {
        let (accounts, id) = setup();

        assert_eq!(
            list(&accounts, request(&id, 2, Some("invalid".into()),),),
            Err(ConversationError::InvalidCursor),
        );
    }

    #[test]
    fn rejects_cursor_from_another_account() {
        let (mut accounts, first_id) = setup();

        let second_id = Uuid::new_v4().to_string();

        accounts.connect(&second_id, "Second").unwrap();

        let first = list(&accounts, request(&first_id, 1, None)).unwrap();

        assert_eq!(
            list(&accounts, request(&second_id, 1, first.next_cursor,),),
            Err(ConversationError::InvalidCursor),
        );
    }

    #[test]
    fn isolates_conversation_identity() {
        let first = Uuid::new_v4().to_string();

        let second = Uuid::new_v4().to_string();

        let a = conversations(&first);
        let b = conversations(&second);

        assert_ne!(a[0].id, b[0].id,);

        assert_eq!(
            a[0].id.as_ref().unwrap().external_id,
            b[0].id.as_ref().unwrap().external_id,
        );
    }
}
