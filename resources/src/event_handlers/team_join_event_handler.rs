use serde_json::Value;

use crate::commands;
use crate::services::{BotConfig, LiveSlackApi, SlackApi};

/// Handles incoming Slack `team_join` events by sending onboarding messages
/// when running outside development mode.
pub async fn handle_team_join_event(body: &Value) {
    let config = BotConfig::from_env();
    handle_team_join_event_with(body, &config, &LiveSlackApi).await;
}

/// Testable implementation of [`handle_team_join_event`] accepting injected config and [`SlackApi`].
pub async fn handle_team_join_event_with(body: &Value, config: &BotConfig, slack: &dyn SlackApi) {
    let Some((user_id, first_name)) = extract_team_join_user(body) else {
        log::warn!("team_join event missing event.user.id");
        return;
    };

    if config.is_development {
        log::info!("Skipping team_join onboarding in development mode");
        return;
    }

    if let Err(err) = commands::onboard_user::run_with(user_id, first_name, slack).await {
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
    use crate::services::mocks::{dev_config, prod_config, MockSlackApi};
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

    #[tokio::test]
    async fn skips_onboarding_in_dev_mode_and_on_missing_user() {
        let slack = MockSlackApi::default();
        let dev = dev_config();
        let prod = prod_config();

        handle_team_join_event_with(&json!({ "event": {} }), &prod, &slack).await;
        handle_team_join_event_with(
            &json!({ "event": { "user": { "id": "U99999", "profile": { "first_name": "Sparky" } } } }),
            &dev,
            &slack,
        )
        .await;
        assert!(slack.opened_conversations.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn runs_onboarding_in_prod_and_handles_errors() {
        let slack = MockSlackApi::default();
        let prod = prod_config();
        let body = json!({
            "event": { "user": { "id": "U99999", "profile": { "first_name": "Sparky" } } }
        });

        handle_team_join_event_with(&body, &prod, &slack).await;
        assert_eq!(slack.opened_conversations.lock().unwrap().len(), 2);

        let failing_slack = MockSlackApi {
            fail_open_conversation: true,
            ..Default::default()
        };
        handle_team_join_event_with(&body, &prod, &failing_slack).await;
    }
}
