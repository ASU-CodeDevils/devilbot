use slack_morphism::api::SlackApiReactionsAddRequest;

use crate::slack::client::{build_bot_token, slack_client};
use crate::BotError;

/// Builds a [`SlackApiReactionsAddRequest`] for adding `reaction` to a message.
pub fn build_add_reaction_request(
    channel: &str,
    timestamp: &str,
    reaction: &str,
) -> SlackApiReactionsAddRequest {
    SlackApiReactionsAddRequest::new(channel.into(), reaction.into(), timestamp.into())
}

/// Adds an emoji reaction to a message identified by its channel and timestamp.
///
/// See <https://api.slack.com/methods/reactions.add>.
pub async fn add(channel: &str, timestamp: &str, reaction: &str) -> Result<(), BotError> {
    let client = slack_client()?;
    let slack_token = build_bot_token()?;
    let session = client.open_session(&slack_token);

    let add_reaction_request = build_add_reaction_request(channel, timestamp, reaction);
    session.reactions_add(&add_reaction_request).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_add_reaction_request() {
        let req = build_add_reaction_request("C123", "123.456", "buns");
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["channel"], "C123");
        assert_eq!(json["timestamp"], "123.456");
        assert_eq!(json["name"], "buns");
    }
}
