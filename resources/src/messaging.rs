use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{discord, is_bot_event, slack, BotError};

/// Designates which messaging platform an incoming event originated from so
/// platform-agnostic logic knows where to route replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessagingPlatform {
    Slack,
    Discord,
}

/// Platform-agnostic representation of an incoming chat message or slash command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomingMessage {
    pub platform: MessagingPlatform,
    pub channel_id: String,
    pub user_id: Option<String>,
    pub text: String,
    pub message_id: Option<String>,
    pub thread_id: Option<String>,
    pub is_bot: bool,
}

/// Platform-agnostic action produced by evaluating an [`IncomingMessage`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandReply {
    pub text: Option<String>,
    pub reaction: Option<String>,
}

/// Parses a Slack Events API `message` payload into a platform-agnostic [`IncomingMessage`].
pub fn parse_slack_message(body: &Value) -> Option<IncomingMessage> {
    let channel_id = body["event"]["channel"].as_str()?.to_string();
    let text = body["event"]["text"].as_str().unwrap_or("").to_string();
    let user_id = body["event"]["user"].as_str().map(ToOwned::to_owned);
    let message_id = body["event"]["event_ts"].as_str().map(ToOwned::to_owned);
    let thread_id = body["event"]["thread_ts"]
        .as_str()
        .filter(|ts| !ts.trim().is_empty())
        .map(ToOwned::to_owned);

    Some(IncomingMessage {
        platform: MessagingPlatform::Slack,
        channel_id,
        user_id,
        text,
        message_id,
        thread_id,
        is_bot: is_bot_event(body),
    })
}

/// Evaluates a parsed [`IncomingMessage`] using client-agnostic command logic.
///
/// Works identically regardless of whether `msg.platform` is
/// [`MessagingPlatform::Slack`] or [`MessagingPlatform::Discord`].
pub fn evaluate_message(msg: &IncomingMessage) -> Option<CommandReply> {
    if msg.is_bot {
        return None;
    }

    let normalized = msg.text.trim().to_ascii_lowercase();
    let text = match normalized.as_str() {
        "ping" => Some("pong".to_string()),
        _ => None,
    };
    let reaction = if normalized.contains("buns") {
        Some("buns".to_string())
    } else {
        None
    };

    if text.is_none() && reaction.is_none() {
        None
    } else {
        Some(CommandReply { text, reaction })
    }
}

/// Sends a message to `channel_id` on the specified [`MessagingPlatform`].
pub async fn send_message(
    platform: MessagingPlatform,
    channel_id: &str,
    text: &str,
) -> Result<(), BotError> {
    match platform {
        MessagingPlatform::Slack => slack::chat::post_message(text, channel_id, true).await,
        MessagingPlatform::Discord => discord::client::send_message(channel_id, text).await,
    }
}

/// Sends a threaded / referenced reply on the specified [`MessagingPlatform`].
pub async fn reply_message(
    platform: MessagingPlatform,
    channel_id: &str,
    parent_message_id: &str,
    text: &str,
) -> Result<(), BotError> {
    match platform {
        MessagingPlatform::Slack => {
            slack::chat::reply_message(text, channel_id, parent_message_id).await
        }
        MessagingPlatform::Discord => {
            discord::client::reply_message(channel_id, parent_message_id, text).await
        }
    }
}

/// Adds an emoji reaction to a message on the specified [`MessagingPlatform`].
pub async fn add_reaction(
    platform: MessagingPlatform,
    channel_id: &str,
    message_id: &str,
    reaction: &str,
) -> Result<(), BotError> {
    match platform {
        MessagingPlatform::Slack => slack::reactions::add(channel_id, message_id, reaction).await,
        MessagingPlatform::Discord => {
            discord::client::add_reaction(channel_id, message_id, reaction).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_slack_message_with_slack_platform_tag() {
        let body = json!({
            "event": {
                "type": "message",
                "channel": "C123",
                "user": "U456",
                "text": "ping",
                "event_ts": "1645903860.916719"
            }
        });
        let parsed = parse_slack_message(&body).expect("parsed message");
        assert_eq!(parsed.platform, MessagingPlatform::Slack);
        assert_eq!(parsed.channel_id, "C123");
        assert_eq!(parsed.user_id.as_deref(), Some("U456"));
        assert!(!parsed.is_bot);
    }

    #[test]
    fn evaluates_commands_identically_for_slack_and_discord() {
        for platform in [MessagingPlatform::Slack, MessagingPlatform::Discord] {
            let ping_msg = IncomingMessage {
                platform,
                channel_id: "CH1".into(),
                user_id: Some("USR1".into()),
                text: "  PiNg ".into(),
                message_id: Some("MSG1".into()),
                thread_id: None,
                is_bot: false,
            };
            assert_eq!(
                evaluate_message(&ping_msg),
                Some(CommandReply {
                    text: Some("pong".into()),
                    reaction: None,
                })
            );

            let buns_msg = IncomingMessage {
                text: "that code is buns".into(),
                ..ping_msg.clone()
            };
            assert_eq!(
                evaluate_message(&buns_msg),
                Some(CommandReply {
                    text: None,
                    reaction: Some("buns".into()),
                })
            );

            let bot_msg = IncomingMessage {
                is_bot: true,
                ..ping_msg
            };
            assert_eq!(evaluate_message(&bot_msg), None);
        }
    }
}
