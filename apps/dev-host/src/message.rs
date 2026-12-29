use anyhow::{Result, bail, ensure};

use uuid::Uuid;

use ucs_plugin_protocol::{
    MAX_TEXT_SIZE,
    v1::{
        ConversationId, MessageContent, SendMessageRequest, SendMessageResponse, SendOutcome,
        TextContent, host_command::Command, message_content::Content, plugin_response::Response,
    },
};

use crate::host::DevHost;

pub async fn send(host: &DevHost, conversation: &ConversationId, text: &str) -> Result<()> {
    ensure!(!text.trim().is_empty(), "Message cannot be empty");

    ensure!(text.len() <= MAX_TEXT_SIZE, "Message exceeds maximum size");

    let request_id = Uuid::new_v4().to_string();

    let request = SendMessageRequest {
        request_id: request_id.clone(),

        conversation: Some(conversation.clone()),

        content: Some(MessageContent {
            content: Some(Content::Text(TextContent { text: text.into() })),
        }),
    };

    let response = host
        .connection()?
        .send_command(Command::SendMessage(request))
        .await?;

    let Response::SendMessage(response) = response else {
        bail!("Unexpected send response");
    };

    handle_response(&request_id, conversation, response)
}

fn handle_response(
    request_id: &str,
    conversation: &ConversationId,
    response: SendMessageResponse,
) -> Result<()> {
    ensure!(
        response.request_id == request_id,
        "Message request ID mismatch"
    );

    let outcome = SendOutcome::try_from(response.outcome)?;

    match outcome {
        SendOutcome::Accepted => {
            let id = response
                .message_id
                .ok_or_else(|| anyhow::anyhow!("Missing accepted message ID"))?;

            ensure!(
                id.conversation.as_ref() == Some(conversation),
                "Message conversation mismatch"
            );

            ensure!(
                !id.external_id.is_empty()
                    && id.external_id.len() <= 1024
                    && !id.external_id.chars().any(char::is_control),
                "Invalid external message ID"
            );

            println!("Message accepted: {}", id.external_id,);

            Ok(())
        }

        SendOutcome::Failed => {
            bail!(
                "Message failed: {}",
                safe_text(
                    response
                        .error_message
                        .as_deref()
                        .unwrap_or("Unknown failure"),
                    512,
                )
            );
        }

        SendOutcome::Unknown => {
            bail!(
                "Message outcome unknown. \
                 Do not retry automatically."
            );
        }

        SendOutcome::Unspecified => {
            bail!("Invalid send outcome");
        }
    }
}

pub fn safe_text(text: &str, limit: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_terminal_escape_characters() {
        assert_eq!(safe_text("\x1b[2JHello", 128), "[2JHello",);
    }

    #[test]
    fn limits_display_length() {
        assert_eq!(safe_text("Hello", 3), "Hel",);
    }

    #[test]
    fn preserves_unicode() {
        assert_eq!(safe_text("नमस्ते", 128), "नमस्ते",);
    }

    #[test]
    fn removes_newline_injection() {
        assert_eq!(safe_text("Hello\nWorld", 128), "HelloWorld",);
    }
}
