use serde_json::Value;
use slack_morphism::SlackHistoryMessage;

use crate::services::{BotConfig, DynamoStore, LiveDynamoStore, LiveSlackApi, SlackApi};
use crate::{commands, is_bot_event, should_process_channel};

/// Handles incoming Slack `message` events.
///
/// Supports:
/// - `"ping"` -> responds with `"pong"`
/// - Messages containing `"buns"` -> increments user's buns count and adds `:buns:` reaction
/// - Threaded replies in `#intros` containing `"welcome to codedevils"` -> reacts and replies once
pub async fn handle_message_event(body: &Value) {
    let config = BotConfig::from_env();
    handle_message_event_with(body, &config, &LiveSlackApi, &LiveDynamoStore).await;
}

/// Testable implementation of [`handle_message_event`] accepting injected config and services.
pub async fn handle_message_event_with(
    body: &Value,
    config: &BotConfig,
    slack: &dyn SlackApi,
    dynamo: &dyn DynamoStore,
) {
    if is_bot_event(body) {
        log::debug!("Ignoring bot message");
        return;
    }

    let Some(channel) = body["event"]["channel"].as_str() else {
        log::warn!("Message event missing channel field");
        return;
    };

    if !should_process_channel(channel, config.is_development, &config.test_channel_id) {
        log::debug!("Skipping message outside test channel in development mode");
        return;
    }

    let text = body["event"]["text"].as_str().unwrap_or("").to_lowercase();
    let timestamp = body["event"]["event_ts"].as_str();
    let user_id = body["event"]["user"].as_str();

    // Dispatch exact-match message commands
    match text.as_str() {
        // Add new commands below and create new async functions for them.
        "ping" => commands::ping::run_with(channel, slack).await,
        _ => log::debug!("No exact command matched for text: {:?}", text),
    }

    // Track "buns" mentions per user
    if text.contains("buns") {
        if let (Some(uid), Some(ts)) = (user_id, timestamp) {
            if let Err(err) = commands::buns::run_with(
                channel,
                uid,
                ts,
                config.buns_table_name.as_deref(),
                slack,
                dynamo,
            )
            .await
            {
                log::error!("Error running buns command: {}", err);
            }
        } else {
            log::warn!("Skipping buns command: missing user or event_ts in payload");
        }
    }

    // Reply once to welcome threads in #intros (avoid calling conversations.replies unless needed)
    let Some(intros_channel_id) = config.intros_channel_id.as_deref() else {
        log::warn!("INTROS_CHANNEL_ID not configured");
        return;
    };

    if let Some(thread_ts) = extract_thread_ts(body) {
        if channel == intros_channel_id && text.contains("welcome to codedevils") {
            let replies = slack
                .get_replies(channel, thread_ts)
                .await
                .unwrap_or_else(|err| {
                    log::error!("Error getting conversation replies: {}", err);
                    vec![]
                });

            if !has_bot_reply(&replies) {
                if let Err(err) =
                    commands::introduction_reply::send_with(thread_ts, intros_channel_id, slack)
                        .await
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
    use crate::services::mocks::{dev_config, prod_config, MockDynamoStore, MockSlackApi};
    use serde_json::json;

    fn bot_history_message() -> SlackHistoryMessage {
        serde_json::from_value(json!({
            "ts": "1645903861.000000",
            "bot_id": "B99999",
            "text": "Already replied"
        }))
        .unwrap()
    }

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
    fn has_bot_reply_detects_bot_and_empty_slices() {
        assert!(!has_bot_reply(&[]));
        assert!(has_bot_reply(&[bot_history_message()]));
    }

    #[tokio::test]
    async fn ignores_bot_messages_and_missing_channel() {
        let slack = MockSlackApi::default();
        let dynamo = MockDynamoStore::default();
        let cfg = prod_config();

        handle_message_event_with(
            &json!({ "event": { "subtype": "bot_message", "channel": "C1", "text": "ping" } }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;
        handle_message_event_with(
            &json!({ "event": { "text": "ping" } }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;

        assert!(slack.posted_messages.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn respects_dev_mode_channel_guard() {
        let slack = MockSlackApi::default();
        let dynamo = MockDynamoStore::default();
        let cfg = dev_config();

        handle_message_event_with(
            &json!({ "event": { "channel": "C_PROD", "text": "ping" } }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;
        assert!(slack.posted_messages.lock().unwrap().is_empty());

        handle_message_event_with(
            &json!({ "event": { "channel": "C_TEST", "text": "PING" } }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;
        assert_eq!(slack.posted_messages.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn triggers_buns_command_and_skips_when_user_or_ts_missing() {
        let slack = MockSlackApi::default();
        let dynamo = MockDynamoStore::default();
        let cfg = prod_config();

        handle_message_event_with(
            &json!({ "event": { "channel": "C1", "text": "that is buns!" } }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;
        assert!(dynamo.increments.lock().unwrap().is_empty());

        handle_message_event_with(
            &json!({
                "event": {
                    "channel": "C1",
                    "text": "so buns",
                    "user": "U777",
                    "event_ts": "123.456"
                }
            }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;
        assert_eq!(dynamo.increments.lock().unwrap().len(), 1);
        assert_eq!(slack.reactions_added.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn replies_once_to_welcome_thread_in_intros_channel() {
        let slack = MockSlackApi::default();
        let dynamo = MockDynamoStore::default();
        let cfg = prod_config();

        let intro_welcome = json!({
            "event": {
                "channel": "C_INTROS",
                "text": "Welcome to CodeDevils!!",
                "thread_ts": "1645903860.916719"
            }
        });

        handle_message_event_with(&intro_welcome, &cfg, &slack, &dynamo).await;
        assert_eq!(slack.replies_sent.lock().unwrap().len(), 1);
        assert_eq!(
            slack.reactions_added.lock().unwrap().len(),
            commands::introduction_reply::INTRO_REACTION_EMOJIS.len()
        );

        // If bot has already replied, skip duplicate reply
        slack
            .canned_replies
            .lock()
            .unwrap()
            .push(bot_history_message());
        handle_message_event_with(&intro_welcome, &cfg, &slack, &dynamo).await;
        assert_eq!(slack.replies_sent.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn handles_missing_intros_config_and_get_replies_error() {
        let slack = MockSlackApi {
            fail_get_replies: true,
            ..Default::default()
        };
        let dynamo = MockDynamoStore::default();

        let mut cfg = prod_config();
        cfg.intros_channel_id = None;
        handle_message_event_with(
            &json!({
                "event": {
                    "channel": "C_INTROS",
                    "text": "welcome to codedevils",
                    "thread_ts": "123.456"
                }
            }),
            &cfg,
            &slack,
            &dynamo,
        )
        .await;
        assert!(slack.replies_sent.lock().unwrap().is_empty());

        // When get_replies errors, falls back to empty replies and still sends reply
        let prod = prod_config();
        handle_message_event_with(
            &json!({
                "event": {
                    "channel": "C_INTROS",
                    "text": "welcome to codedevils",
                    "thread_ts": "123.456"
                }
            }),
            &prod,
            &slack,
            &dynamo,
        )
        .await;
        assert_eq!(slack.replies_sent.lock().unwrap().len(), 1);
    }
}
