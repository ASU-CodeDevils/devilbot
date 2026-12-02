use std::sync::OnceLock;

use slack_morphism::prelude::{SlackClientHyperConnector, SlackClientHyperHttpsConnector};
use slack_morphism::{SlackApiToken, SlackApiTokenValue, SlackClient};

use crate::{get_env_var, BotError};

/// Shared Slack HTTP client reused across Lambda invocations.
static SLACK_CLIENT: OnceLock<SlackClient<SlackClientHyperHttpsConnector>> = OnceLock::new();

/// Environment variable storing the Slack bot OAuth token (`xoxb-...`).
pub const SLACK_API_BOT_TOKEN: &str = "SLACK_API_BOT_TOKEN";

/// Environment variable storing the Slack user OAuth token (`xoxp-...`).
pub const SLACK_API_USER_TOKEN: &str = "SLACK_API_USER_TOKEN";

/// Returns a lazily initialized Slack HTTP client backed by hyper + rustls.
pub fn slack_client() -> Result<&'static SlackClient<SlackClientHyperHttpsConnector>, BotError> {
    if let Some(client) = SLACK_CLIENT.get() {
        return Ok(client);
    }
    // Both aws-sdk-dynamodb (aws-lc-rs) and slack-morphism (ring) enable rustls crypto features,
    // so rustls 0.23 requires installing a default CryptoProvider explicitly.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let connector = SlackClientHyperConnector::new()?;
    let client = SlackClient::new(connector);
    Ok(SLACK_CLIENT.get_or_init(|| client))
}

/// Reads the Slack bot API token from `SLACK_API_BOT_TOKEN` and wraps it in a [`SlackApiToken`].
pub fn build_bot_token() -> Result<SlackApiToken, BotError> {
    build_token_from_env(SLACK_API_BOT_TOKEN)
}

/// Reads the Slack user API token from `SLACK_API_USER_TOKEN` and wraps it in a [`SlackApiToken`].
pub fn build_user_token() -> Result<SlackApiToken, BotError> {
    build_token_from_env(SLACK_API_USER_TOKEN)
}

/// Selects either the bot token or the user token based on `is_bot_token`.
pub fn build_token(is_bot_token: bool) -> Result<SlackApiToken, BotError> {
    if is_bot_token {
        build_bot_token()
    } else {
        build_user_token()
    }
}

fn build_token_from_env(env_var: &str) -> Result<SlackApiToken, BotError> {
    let slack_token_string = get_env_var(env_var)?;
    let token_value: SlackApiTokenValue = slack_token_string.into();
    Ok(SlackApiToken::new(token_value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slack_client_initializes_and_reuses_singleton() {
        let first = slack_client().expect("initializes client") as *const _;
        let second = slack_client().expect("reuses client") as *const _;
        assert_eq!(first, second);
    }
}
