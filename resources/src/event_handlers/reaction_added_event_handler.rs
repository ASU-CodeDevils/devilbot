use serde_json::Value;

use crate::{get_env_var, is_development, should_process_channel, slack};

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

    let test_channel_id = get_env_var("TEST_CHANNEL_ID").unwrap_or_default();
    if !should_process_channel(channel, is_development(), &test_channel_id) {
        log::debug!("Skipping reaction outside test channel in development mode");
        return;
    }

    if should_copy_reaction(reaction) {
        if let Err(err) = slack::reactions::add(channel, timestamp, reaction).await {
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
}
