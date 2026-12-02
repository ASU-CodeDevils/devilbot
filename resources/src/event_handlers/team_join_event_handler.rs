use serde_json::Value;

use crate::{commands, is_development};

/// Handles incoming Slack `team_join` events by sending onboarding messages
/// when running outside development mode.
pub async fn handle_team_join_event(body: &Value) {
    let Some((user_id, first_name)) = extract_team_join_user(body) else {
        log::warn!("team_join event missing event.user.id");
        return;
    };

    if is_development() {
        log::info!("Skipping team_join onboarding in development mode");
        return;
    }

    if let Err(err) = commands::onboard_user::run(user_id, first_name).await {
        log::error!("Error onboarding new workspace member: {}", err);
    }
}

/// Extracts `(user_id, first_name)` from a `team_join` payload.
/// Falls back to an empty string when `first_name` is absent.
pub fn extract_team_join_user(body: &Value) -> Option<(&str, &str)> {
    let user_id = body["event"]["user"]["id"].as_str()?;
    let first_name = body["event"]["user"]["profile"]["first_name"]
        .as_str()
        .unwrap_or("");
    Some((user_id, first_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_user_id_and_first_name() {
        let body = json!({
            "event": {
                "user": {
                    "id": "U99999",
                    "profile": { "first_name": "Sparky" }
                }
            }
        });
        assert_eq!(extract_team_join_user(&body), Some(("U99999", "Sparky")));
    }

    #[test]
    fn defaults_missing_first_name_to_empty_string() {
        let body = json!({
            "event": { "user": { "id": "U99999" } }
        });
        assert_eq!(extract_team_join_user(&body), Some(("U99999", "")));
    }

    #[test]
    fn returns_none_when_user_id_missing() {
        assert_eq!(extract_team_join_user(&json!({ "event": {} })), None);
    }
}
