use std::time::Instant;

use ucs_plugin_protocol::v1::{
    CommandError, ErrorCode, HealthResponse, HostCommand, PluginResponse, ShutdownResponse,
    host_command::Command, plugin_response::Response,
};

pub struct Handler {
    started_at: Instant,
}

pub struct CommandResult {
    pub response: PluginResponse,
    pub shutdown: bool,
}

impl Handler {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
        }
    }

    pub fn handle(&mut self, command: HostCommand) -> CommandResult {
        let mut shutdown = false;

        let response = match command.command {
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

            shutdown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ucs_plugin_protocol::v1::{HealthRequest, ListConversationsRequest, ShutdownRequest};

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
    fn rejects_unsupported_command() {
        let mut handler = Handler::new();

        let result = handler.handle(command(Command::ListConversations(
            ListConversationsRequest::default(),
        )));

        assert!(!result.shutdown);

        assert!(matches!(
            result.response.response,

            Some(Response::Error(error))
                if error.code
                    == ErrorCode::UnsupportedOperation
                        as i32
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
}
