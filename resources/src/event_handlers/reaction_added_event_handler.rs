use serde_json::Value;

use crate::services::{BotConfig, LiveSlackApi, SlackApi};
use crate::should_process_channel;

/// Emojis that DevilBot mirrors whenever someone reacts with them.
/// Please keep this list alphabetized.
pub const EMOJIS_TO_COPY: &[&str] = &[
    "100",
    "beer",
    "buns",
    "catjam",
    "codedevils_flash",
    "codedevils_rainbow_fast",
    "distressed_salamander",
    "fax",
    "ferris_happy",
    "fishjam",
    "heart",
    "kek",
    "kekhands",
    "kekleave",
    "keks",
    "kekthar",
    "kekw",
    "kekwoo",
    "kekzos",
    "party-ferris",
    "party-pogfish-pogging",
    "party_blob",
    "partywizard",
    "pepehands",
    "pepehands-6102",
    "pepelol",
    "peperun",
    "pesfuckyou",
    "pog",
    "pogfish-fast",
    "pogfish-pogging",
    "rust_logo",
    "sadkek",
    "temple-of-rust",
];

/// Handles incoming Slack `reaction_added` events by echoing curated emojis.
pub async fn handle_reaction_added_event(body: &Value) {
    let config = BotConfig::from_env();
    handle_reaction_added_event_with(body, &config, &LiveSlackApi).await;
}

/// Testable implementation of [`handle_reaction_added_event`] accepting injected config and [`SlackApi`].
pub async fn handle_reaction_added_event_with(
    body: &Value,
    config: &BotConfig,
    slack: &dyn SlackApi,
) {
    let Some((reaction, channel, timestamp)) = extract_reaction_fields(body) else {
        log::warn!("reaction_added event missing reaction, channel, or ts field");
        return;
    };

    log::debug!(
        "Parsed reaction_added event: reaction={}, channel={}, ts={}",
        reaction,
        channel,
        timestamp
    );

    if !should_process_channel(channel, config.is_development, &config.test_channel_id) {
        log::debug!("Skipping reaction outside test channel in development mode");
        return;
    }

    if should_copy_reaction(reaction) {
        if let Err(err) = slack.add_reaction(channel, timestamp, reaction).await {
            log::error!("Error adding reaction '{}': {}", reaction, err);
        }
    }
}

/// Extracts `(reaction, channel, timestamp)` from a `reaction_added` payload.
pub fn extract_reaction_fields(body: &Value) -> Option<(&str, &str, &str)> {
    let reaction = body["event"]["reaction"].as_str()?;
    let channel = body["event"]["item"]["channel"].as_str()?;
    let timestamp = body["event"]["item"]["ts"].as_str()?;
    Some((reaction, channel, timestamp))
}

/// Returns `true` if `reaction` is in [`EMOJIS_TO_COPY`].
pub fn should_copy_reaction(reaction: &str) -> bool {
    EMOJIS_TO_COPY.contains(&reaction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mocks::{dev_config, prod_config, MockSlackApi};
    use serde_json::json;

    #[test]
    fn extracts_valid_reaction_fields() {
        let body = json!({
            "event": {
                "reaction": "buns",
                "item": {
                    "channel": "C123",
                    "ts": "1645903860.916719"
                }
            }
        });
        assert_eq!(
            extract_reaction_fields(&body),
            Some(("buns", "C123", "1645903860.916719"))
        );
    }

    #[test]
    fn returns_none_when_reaction_fields_missing() {
        assert_eq!(extract_reaction_fields(&json!({ "event": {} })), None);
    }

    #[test]
    fn copies_only_curated_reactions() {
        assert!(should_copy_reaction("buns"));
        assert!(should_copy_reaction("rust_logo"));
        assert!(!should_copy_reaction("thumbsdown"));
    }

    #[tokio::test]
    async fn mirrors_curated_reaction_and_skips_unlisted_or_outside_dev_channel() {
        let slack = MockSlackApi::default();
        let dev = dev_config();
        let prod = prod_config();

        // Missing fields -> ignored
        handle_reaction_added_event_with(&json!({ "event": {} }), &prod, &slack).await;
        // Outside test channel in dev mode -> ignored
        handle_reaction_added_event_with(
            &json!({ "event": { "reaction": "buns", "item": { "channel": "C_PROD", "ts": "1.0" } } }),
            &dev,
            &slack,
        )
        .await;
        // Non-curated reaction -> ignored
        handle_reaction_added_event_with(
            &json!({ "event": { "reaction": "wave", "item": { "channel": "C_PROD", "ts": "1.0" } } }),
            &prod,
            &slack,
        )
        .await;
        assert!(slack.reactions_added.lock().unwrap().is_empty());

        // Curated reaction in prod -> mirrored
        handle_reaction_added_event_with(
            &json!({ "event": { "reaction": "buns", "item": { "channel": "C_PROD", "ts": "1.0" } } }),
            &prod,
            &slack,
        )
        .await;
        assert_eq!(
            slack.reactions_added.lock().unwrap().as_slice(),
            &[("C_PROD".into(), "1.0".into(), "buns".into())]
        );
    }

    #[tokio::test]
    async fn handles_add_reaction_error_without_panicking() {
        let slack = MockSlackApi {
            fail_add_reaction: true,
            ..Default::default()
        };
        let prod = prod_config();
        handle_reaction_added_event_with(
            &json!({ "event": { "reaction": "buns", "item": { "channel": "C_PROD", "ts": "1.0" } } }),
            &prod,
            &slack,
        )
        .await;
    }
}
