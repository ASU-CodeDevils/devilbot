use serde_json::Value;
use slack_morphism::SlackHistoryMessage;

use crate::slack::conversations::get_replies;
use crate::{commands, get_env_var, is_bot_event, is_development, should_process_channel};

/// Handles incoming Slack `message` events.
///
/// Supports:
/// - `"ping"` -> responds with `"pong"`
/// - Messages containing `"buns"` -> increments user's buns count and adds `:buns:` reaction
/// - Threaded replies in `#intros` containing `"welcome to codedevils"` -> reacts and replies once
pub async fn handle_message_event(body: &Value) {
    if is_bot_event(body) {
        log::debug!("Ignoring bot message");
        return;
    }

    let Some(channel) = body["event"]["channel"].as_str() else {
        log::warn!("Message event missing channel field");
        return;
    };

    let test_channel_id = get_env_var("TEST_CHANNEL_ID").unwrap_or_default();
    if !should_process_channel(channel, is_development(), &test_channel_id) {
        log::debug!("Skipping message outside test channel in development mode");
        return;
    }

    let text = body["event"]["text"].as_str().unwrap_or("").to_lowercase();
    let timestamp = body["event"]["event_ts"].as_str();
    let user_id = body["event"]["user"].as_str();

    // Dispatch exact-match message commands
    match text.as_str() {
        // Add new commands below and create new async functions for them.
        "ping" => commands::ping::run(channel).await,
        _ => log::debug!("No exact command matched for text: {:?}", text),
    }

    // Track "buns" mentions per user
    if text.contains("buns") {
        if let (Some(uid), Some(ts)) = (user_id, timestamp) {
            if let Err(err) = commands::buns::run(channel, uid, ts).await {
                log::error!("Error running buns command: {}", err);
            }
        } else {
            log::warn!("Skipping buns command: missing user or event_ts in payload");
        }
    }

    // Reply once to welcome threads in #intros (avoid calling conversations.replies unless needed)
    let intros_channel_id = match get_env_var("INTROS_CHANNEL_ID") {
        Ok(id) => id,
        Err(err) => {
            log::warn!("INTROS_CHANNEL_ID not configured: {}", err);
            return;
        }
    };

    if let Some(thread_ts) = extract_thread_ts(body) {
        if channel == intros_channel_id && text.contains("welcome to codedevils") {
            let replies = get_replies(channel, thread_ts).await.unwrap_or_else(|err| {
                log::error!("Error getting conversation replies: {}", err);
                vec![]
            });

            if !has_bot_reply(&replies) {
                if let Err(err) =
                    commands::introduction_reply::send(thread_ts, &intros_channel_id).await
                {
                    log::error!("Error running introduction reply command: {}", err);
                }
            }
        }
    }
}

/// Extracts a non-empty `event.thread_ts` value if the message is part of a thread.
pub fn extract_thread_ts(body: &Value) -> Option<&str> {
    body["event"]["thread_ts"]
        .as_str()
        .filter(|ts| !ts.trim().is_empty())
}

/// Returns `true` if any message in `replies` was sent by a bot.
pub fn has_bot_reply(replies: &[SlackHistoryMessage]) -> bool {
    replies.iter().any(|msg| msg.sender.bot_id.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extract_thread_ts_returns_none_for_missing_or_empty() {
        assert_eq!(extract_thread_ts(&json!({ "event": {} })), None);
        assert_eq!(
            extract_thread_ts(&json!({ "event": { "thread_ts": "" } })),
            None
        );
        assert_eq!(
            extract_thread_ts(&json!({ "event": { "thread_ts": "   " } })),
            None
        );
    }

    #[test]
    fn extract_thread_ts_returns_valid_timestamp() {
        let body = json!({ "event": { "thread_ts": "1645903860.916719" } });
        assert_eq!(extract_thread_ts(&body), Some("1645903860.916719"));
    }

    #[test]
    fn has_bot_reply_handles_empty_slice() {
        assert!(!has_bot_reply(&[]));
    }
}
