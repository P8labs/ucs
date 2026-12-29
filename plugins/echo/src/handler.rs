use std::time::Instant;

use ucs_plugin_protocol::v1::{
    Account, AccountOperationResponse, AccountStatus, CommandError, ErrorCode, HealthResponse,
    HostCommand, PluginEvent, PluginResponse, ShutdownResponse, host_command::Command,
    plugin_response::Response,
};

use crate::{
    account::{AccountError, AccountManager},
    conversation, events, message,
};

pub struct Handler {
    started_at: Instant,
    accounts: AccountManager,
}

pub struct CommandResult {
    pub response: PluginResponse,
    pub events: Vec<PluginEvent>,
    pub shutdown: bool,
}

impl Handler {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            accounts: AccountManager::default(),
        }
    }

    pub fn handle(&mut self, command: HostCommand) -> CommandResult {
        let mut shutdown = false;
        let mut emitted = Vec::new();
        let response = match command.command {
            Some(Command::ConnectAccount(request)) => {
                let result = self
                    .accounts
                    .connect(&request.account_id, &request.display_name);

                emit_account_update(&result, &mut emitted);

                if let Ok(account) = &result {
                    for conversation in conversation::conversations(&account.id) {
                        emitted.push(events::conversation_updated(conversation));
                    }
                }

                Response::ConnectAccount(operation_response(request.account_id, result))
            }

            Some(Command::RestoreAccount(request)) => {
                let result = self.accounts.restore(&request.account_id);

                emit_account_update(&result, &mut emitted);

                Response::RestoreAccount(operation_response(request.account_id, result))
            }

            Some(Command::DisconnectAccount(request)) => {
                let result = self.accounts.disconnect(&request.account_id);

                emit_account_update(&result, &mut emitted);

                Response::DisconnectAccount(operation_response(request.account_id, result))
            }

            Some(Command::RemoveAccount(request)) => {
                let result = self.accounts.remove(&request.account_id);

                Response::RemoveAccount(operation_response(request.account_id, result))
            }

            Some(Command::ListConversations(request)) => {
                match conversation::list(&self.accounts, request) {
                    Ok(response) => Response::ListConversations(response),
                    Err(error) => Response::Error(CommandError {
                        code: error.code() as i32,
                        message: error.message().into(),
                        retry_after_ms: None,
                    }),
                }
            }

            Some(Command::SendMessage(request)) => match message::send(&self.accounts, request) {
                Ok(result) => {
                    emitted.push(events::message_received(result.incoming));

                    Response::SendMessage(result.response)
                }

                Err(error) => Response::Error(CommandError {
                    code: error.code() as i32,

                    message: error.message().into(),

                    retry_after_ms: None,
                }),
            },
            Some(Command::Health(_)) => Response::Health(HealthResponse {
                healthy: true,

                uptime_seconds: self.started_at.elapsed().as_secs(),

                detail: "Echo plugin operational".into(),
            }),

            Some(Command::Shutdown(_)) => {
                shutdown = true;

                Response::Shutdown(ShutdownResponse { accepted: true })
            }

            Some(_) => Response::Error(CommandError {
                code: ErrorCode::UnsupportedOperation as i32,

                message: "Command not implemented".into(),

                retry_after_ms: None,
            }),

            None => Response::Error(CommandError {
                code: ErrorCode::InvalidArgument as i32,

                message: "Missing command payload".into(),

                retry_after_ms: None,
            }),
        };

        CommandResult {
            response: PluginResponse {
                correlation_id: command.correlation_id,
                response: Some(response),
            },

            events: emitted,
            shutdown,
        }
    }
}

fn operation_response(
    account_id: String,
    result: Result<Account, AccountError>,
) -> AccountOperationResponse {
    match result {
        Ok(_) => AccountOperationResponse {
            account_id,
            accepted: true,
            error_message: None,
        },

        Err(error) => AccountOperationResponse {
            account_id,
            accepted: false,
            error_message: Some(error.message().into()),
        },
    }
}

fn emit_account_update(result: &Result<Account, AccountError>, emitted: &mut Vec<PluginEvent>) {
    if let Ok(account) = result {
        emitted.push(events::account_updated(account.clone()));

        emitted.push(events::account_status_changed(
            account.id.clone(),
            AccountStatus::try_from(account.status).unwrap_or(AccountStatus::Unspecified),
            None,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ucs_plugin_protocol::v1::{HealthRequest, ShutdownRequest};

    fn command(payload: Command) -> HostCommand {
        HostCommand {
            correlation_id: "test-command".into(),
            command: Some(payload),
        }
    }

    #[test]
    fn reports_healthy() {
        let mut handler = Handler::new();

        let result = handler.handle(command(Command::Health(HealthRequest {})));

        assert!(!result.shutdown);

        assert_eq!(result.response.correlation_id, "test-command",);

        assert!(matches!(
            result.response.response,

            Some(Response::Health(response))
                if response.healthy
        ));
    }

    #[test]
    fn accepts_shutdown() {
        let mut handler = Handler::new();

        let result = handler.handle(command(Command::Shutdown(ShutdownRequest {
            reason: "Test shutdown".into(),

            grace_period_ms: 1000,
        })));

        assert!(result.shutdown);

        assert!(matches!(
            result.response.response,

            Some(Response::Shutdown(response))
                if response.accepted
        ));
    }

    #[test]
    fn rejects_missing_command() {
        let mut handler = Handler::new();

        let result = handler.handle(HostCommand {
            correlation_id: "missing".into(),

            command: None,
        });

        assert!(matches!(
            result.response.response,

            Some(Response::Error(error))
                if error.code
                    == ErrorCode::InvalidArgument
                        as i32
        ));
    }

    #[test]
    fn send_emits_incoming_message() {
        use ucs_plugin_protocol::v1::{
            ConnectAccountRequest, ConversationId, MessageContent, SendMessageRequest, SendOutcome,
            Source, TextContent, message_content::Content, plugin_event::Event,
        };

        let mut handler = Handler::new();

        let account_id = uuid::Uuid::new_v4().to_string();

        handler.handle(command(Command::ConnectAccount(ConnectAccountRequest {
            account_id: account_id.clone(),

            display_name: "Echo".into(),
        })));

        let result = handler.handle(command(Command::SendMessage(SendMessageRequest {
            request_id: uuid::Uuid::new_v4().to_string(),

            conversation: Some(ConversationId {
                source: Some(Source {
                    plugin_id: "org.ucs.echo".into(),

                    account_id,
                }),

                external_id: "echo-chat".into(),
            }),

            content: Some(MessageContent {
                content: Some(Content::Text(TextContent {
                    text: "Hello UCS".into(),
                })),
            }),
        })));

        assert!(matches!(
            result.response.response,
            Some(Response::SendMessage(response))
                if response.outcome
                    == SendOutcome::Accepted as i32
        ));

        assert_eq!(result.events.len(), 1);

        assert!(matches!(
            &result.events[0].event,
            Some(Event::MessageReceived(update))
                if update.message.is_some()
        ));
    }
    #[test]
    fn connect_emits_account_events() {
        use ucs_plugin_protocol::v1::{ConnectAccountRequest, plugin_event::Event};

        let mut handler = Handler::new();

        let id = uuid::Uuid::new_v4().to_string();

        let result = handler.handle(command(Command::ConnectAccount(ConnectAccountRequest {
            account_id: id.clone(),
            display_name: "Echo".into(),
        })));

        assert!(matches!(
            result.response.response,
            Some(Response::ConnectAccount(response))
                if response.accepted
                    && response.account_id == id
        ));

        assert_eq!(result.events.len(), 5);

        assert!(matches!(
            &result.events[0].event,
            Some(Event::AccountUpdated(update))
                if update.account.as_ref()
                    .is_some_and(|a| a.id == id)
        ));

        assert!(matches!(
            &result.events[1].event,
            Some(Event::AccountStatusChanged(update))
                if update.account_id == id
                    && update.status
                        == AccountStatus::Connected as i32
        ));

        for event in &result.events[2..] {
            assert!(matches!(
                &event.event,
                Some(Event::ConversationUpdated(update))
                    if update.conversation
                        .as_ref()
                        .and_then(|c| c.id.as_ref())
                        .and_then(|id| id.source.as_ref())
                        .is_some_and(|source| {
                            source.account_id == id
                        })
            ));
        }
    }

    #[test]
    fn invalid_account_emits_no_events() {
        use ucs_plugin_protocol::v1::ConnectAccountRequest;

        let mut handler = Handler::new();

        let result = handler.handle(command(Command::ConnectAccount(ConnectAccountRequest {
            account_id: "invalid".into(),
            display_name: "Echo".into(),
        })));

        assert!(matches!(
            result.response.response,
            Some(Response::ConnectAccount(response))
                if !response.accepted
        ));

        assert!(result.events.is_empty());
    }
}
