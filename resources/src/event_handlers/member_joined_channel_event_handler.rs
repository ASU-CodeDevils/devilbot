use serde_json::Value;

use crate::services::{BotConfig, LiveSlackApi, SlackApi};
use crate::{commands, should_process_channel};

/// Environment variable storing the Slack channel ID for the DevilBot Dev channel.
pub const DEVILBOT_DEV_CHANNEL_ID_ENV: &str = "DEVILBOT_DEV_CHANNEL_ID";

/// Handles incoming Slack `member_joined_channel` events.
///
/// When a member joins the configured DevilBot Dev channel, posts an onboarding
/// welcome message in the channel and mentions the user who joined.
pub async fn handle_member_joined_channel_event(body: &Value) {
    let config = BotConfig::from_env();
    handle_member_joined_channel_event_with(body, &config, &LiveSlackApi).await;
}

/// Testable implementation of [`handle_member_joined_channel_event`] accepting injected dependencies.
pub async fn handle_member_joined_channel_event_with(
    body: &Value,
    config: &BotConfig,
    slack: &dyn SlackApi,
) {
    let Some((user_id, channel)) = extract_member_joined_fields(body) else {
        log::warn!("member_joined_channel event missing user or channel field");
        return;
    };

    if !should_process_channel(channel, config.is_development, &config.test_channel_id) {
        log::debug!("Skipping member_joined_channel outside test channel in development mode");
        return;
    }

    let Some(dev_channel_id) = config.devilbot_dev_channel_id.as_deref() else {
        log::warn!(
            "{} is not configured; ignoring member_joined_channel",
            DEVILBOT_DEV_CHANNEL_ID_ENV
        );
        return;
    };

    if should_send_dev_welcome(channel, dev_channel_id) {
        if let Err(err) = commands::devilbot_dev_welcome::send_with(channel, user_id, slack).await {
            log::error!(
                "Error sending DevilBot Dev welcome message in channel {}: {}",
                channel,
                err
            );
        }
    }
}

/// Extracts `(user_id, channel_id)` from a `member_joined_channel` event payload.
pub fn extract_member_joined_fields(body: &Value) -> Option<(&str, &str)> {
    let user_id = body["event"]["user"].as_str().filter(|s| !s.is_empty())?;
    let channel = body["event"]["channel"]
        .as_str()
        .filter(|s| !s.is_empty())?;
    Some((user_id, channel))
}

/// Returns `true` when `channel` matches the configured DevilBot Dev channel ID.
pub fn should_send_dev_welcome(channel: &str, dev_channel_id: &str) -> bool {
    !dev_channel_id.is_empty() && channel == dev_channel_id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mocks::{dev_config, prod_config, MockSlackApi};
    use serde_json::json;

    #[test]
    fn extracts_user_and_channel_from_member_joined_event() {
        let body = json!({
            "type": "event_callback",
            "event": {
                "type": "member_joined_channel",
                "user": "W06GH7XHN",
                "channel": "CDEV12345",
                "channel_type": "C"
            }
        });
        assert_eq!(
            extract_member_joined_fields(&body),
            Some(("W06GH7XHN", "CDEV12345"))
        );
    }

    #[test]
    fn returns_none_when_required_fields_missing_or_empty() {
        assert_eq!(extract_member_joined_fields(&json!({ "event": {} })), None);
        assert_eq!(
            extract_member_joined_fields(&json!({
                "event": { "user": "", "channel": "CDEV12345" }
            })),
            None
        );
    }

    #[test]
    fn matches_only_configured_dev_channel() {
        assert!(should_send_dev_welcome("CDEV12345", "CDEV12345"));
        assert!(!should_send_dev_welcome("COTHER999", "CDEV12345"));
        assert!(!should_send_dev_welcome("CDEV12345", ""));
    }

    #[tokio::test]
    async fn posts_welcome_when_joining_configured_dev_channel() {
        let slack = MockSlackApi::default();
        let body = json!({
            "event": {
                "type": "member_joined_channel",
                "user": "U12345",
                "channel": "C_DEVILBOT_DEV"
            }
        });
        handle_member_joined_channel_event_with(&body, &prod_config(), &slack).await;
        let posted = slack.posted_messages.lock().unwrap();
        assert_eq!(posted.len(), 1);
        assert_eq!(posted[0].1, "C_DEVILBOT_DEV");
        assert!(posted[0].0.contains("<@U12345>"));
    }

    #[tokio::test]
    async fn skips_when_missing_fields_dev_restricted_unconfigured_or_other_channel() {
        let slack = MockSlackApi::default();
        let event = json!({
            "event": {
                "type": "member_joined_channel",
                "user": "U12345",
                "channel": "C_DEVILBOT_DEV"
            }
        });

        // Missing fields
        handle_member_joined_channel_event_with(&json!({ "event": {} }), &prod_config(), &slack)
            .await;

        // Dev mode blocks non-test channels
        handle_member_joined_channel_event_with(&event, &dev_config(), &slack).await;

        // Unconfigured DEVILBOT_DEV_CHANNEL_ID
        let mut unconfigured = prod_config();
        unconfigured.devilbot_dev_channel_id = None;
        handle_member_joined_channel_event_with(&event, &unconfigured, &slack).await;

        // Unrelated channel
        let other_channel = json!({
            "event": {
                "type": "member_joined_channel",
                "user": "U12345",
                "channel": "C_GENERAL"
            }
        });
        handle_member_joined_channel_event_with(&other_channel, &prod_config(), &slack).await;

        assert!(slack.posted_messages.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn handles_slack_error_gracefully() {
        let slack = MockSlackApi {
            fail_post_message: true,
            ..MockSlackApi::default()
        };
        let event = json!({
            "event": {
                "type": "member_joined_channel",
                "user": "U12345",
                "channel": "C_DEVILBOT_DEV"
            }
        });
        handle_member_joined_channel_event_with(&event, &prod_config(), &slack).await;
        assert!(slack.posted_messages.lock().unwrap().is_empty());
    }
}
