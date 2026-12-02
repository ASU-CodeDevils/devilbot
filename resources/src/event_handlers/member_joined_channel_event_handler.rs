use serde_json::Value;

use crate::{commands, get_env_var, is_development, should_process_channel};

/// Environment variable storing the Slack channel ID for the DevilBot Dev channel.
pub const DEVILBOT_DEV_CHANNEL_ID_ENV: &str = "DEVILBOT_DEV_CHANNEL_ID";

/// Handles incoming Slack `member_joined_channel` events.
///
/// When a member joins the configured DevilBot Dev channel, posts an onboarding
/// welcome message in the channel and mentions the user who joined.
pub async fn handle_member_joined_channel_event(body: &Value) {
    let Some((user_id, channel)) = extract_member_joined_fields(body) else {
        log::warn!("member_joined_channel event missing user or channel field");
        return;
    };

    let test_channel_id = get_env_var("TEST_CHANNEL_ID").unwrap_or_default();
    if !should_process_channel(channel, is_development(), &test_channel_id) {
        log::debug!("Skipping member_joined_channel outside test channel in development mode");
        return;
    }

    let dev_channel_id = match get_env_var(DEVILBOT_DEV_CHANNEL_ID_ENV) {
        Ok(id) => id,
        Err(err) => {
            log::warn!(
                "{} is not configured; ignoring member_joined_channel: {}",
                DEVILBOT_DEV_CHANNEL_ID_ENV,
                err
            );
            return;
        }
    };

    if should_send_dev_welcome(channel, &dev_channel_id) {
        if let Err(err) = commands::devilbot_dev_welcome::send(channel, user_id).await {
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
}
