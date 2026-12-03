use std::collections::HashMap;

use slack_morphism::api::SlackApiUsersInfoRequest;
use slack_morphism::SlackUser;

use crate::slack::client::{build_bot_token, slack_client};
use crate::BotError;

/// Retrieves full Slack user metadata for `user_id` (workspace `U...` or Enterprise Grid `W...` ID)
/// using the [`users.info`](https://api.slack.com/methods/users.info) Web API (`users:read` scope).
///
/// > Note: Slack's `users.identity` endpoint only returns the identity of the caller for
/// > Sign-in-with-Slack user tokens and does not accept an arbitrary user/enterprise ID parameter.
/// > `users.info` is the Slack-supported API for mapping any user or enterprise ID to a canonical name.
pub async fn get_user_info(user_id: &str) -> Result<SlackUser, BotError> {
    if user_id.trim().is_empty() {
        return Err("User ID must not be empty".into());
    }

    let client = slack_client()?;
    let slack_token = build_bot_token()?;
    let session = client.open_session(&slack_token);

    let request = SlackApiUsersInfoRequest::new(user_id.into());
    let response = session.users_info(&request).await?;
    Ok(response.user)
}

/// Maps a Slack user or enterprise user ID (`U...` / `W...`) to a human-readable canonical name
/// via Slack's `users.info` API.
pub async fn get_canonical_name(user_id: &str) -> Result<String, BotError> {
    let user = get_user_info(user_id).await?;
    Ok(extract_canonical_name(&user))
}

/// Resolves a batch of unique Slack user IDs to canonical display names.
///
/// If an individual lookup fails (e.g., transient API error or unknown ID),
/// that entry gracefully falls back to the raw user ID so callers such as
/// leaderboards still render cleanly.
pub async fn resolve_canonical_names(user_ids: &[String]) -> HashMap<String, String> {
    let mut resolved = HashMap::with_capacity(user_ids.len());
    for id in user_ids {
        if resolved.contains_key(id) {
            continue;
        }
        let name = match get_canonical_name(id).await {
            Ok(canonical) => canonical,
            Err(err) => {
                log::warn!("Failed to resolve canonical user name from Slack: {}", err);
                id.clone()
            }
        };
        resolved.insert(id.clone(), name);
    }
    resolved
}

/// Extracts the preferred canonical display name from a [`SlackUser`] record.
///
/// Priority order (skipping `None` or blank/whitespace-only strings):
/// 1. `profile.display_name`
/// 2. `profile.real_name`
/// 3. `user.real_name`
/// 4. `user.name` (Slack handle)
/// 5. `user.id` (fallback)
pub fn extract_canonical_name(user: &SlackUser) -> String {
    let non_empty = |opt: Option<&str>| -> Option<String> {
        opt.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    };

    if let Some(profile) = user.profile.as_ref() {
        if let Some(name) = non_empty(profile.display_name.as_deref()) {
            return name;
        }
        if let Some(name) = non_empty(profile.real_name.as_deref()) {
            return name;
        }
    }

    if let Some(name) = non_empty(user.real_name.as_deref()) {
        return name;
    }

    if let Some(name) = non_empty(user.name.as_deref()) {
        return name;
    }

    user.id.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use slack_morphism::{SlackUserFlags, SlackUserId, SlackUserProfile};

    fn base_user(id: &str) -> SlackUser {
        SlackUser::new(SlackUserId(id.to_string()), SlackUserFlags::new())
    }

    #[test]
    fn prefers_profile_display_name_when_present() {
        let profile = SlackUserProfile::new()
            .with_display_name("SparkyDev".to_string())
            .with_real_name("Sparky Sun Devil".to_string());
        let user = base_user("W12345")
            .with_name("sparky".to_string())
            .with_real_name("Top Level Name".to_string())
            .with_profile(profile);

        assert_eq!(extract_canonical_name(&user), "SparkyDev");
    }

    #[test]
    fn falls_back_to_profile_real_name_when_display_name_is_blank() {
        let profile = SlackUserProfile::new()
            .with_display_name("   ".to_string())
            .with_real_name("Sparky Sun Devil".to_string());
        let user = base_user("W12345")
            .with_name("sparky".to_string())
            .with_profile(profile);

        assert_eq!(extract_canonical_name(&user), "Sparky Sun Devil");
    }

    #[test]
    fn falls_back_to_top_level_real_name_then_username_then_id() {
        let user_with_real = base_user("W12345")
            .with_real_name("Jason Michelson".to_string())
            .with_name("jsontm".to_string());
        assert_eq!(extract_canonical_name(&user_with_real), "Jason Michelson");

        let user_with_handle = base_user("W12345").with_name("jsontm".to_string());
        assert_eq!(extract_canonical_name(&user_with_handle), "jsontm");

        let bare_user = base_user("W12345");
        assert_eq!(extract_canonical_name(&bare_user), "W12345");
    }

    #[tokio::test]
    async fn get_user_info_rejects_empty_user_id() {
        assert!(get_user_info("").await.is_err());
        assert!(get_user_info("   ").await.is_err());
    }
}
