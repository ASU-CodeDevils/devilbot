use slack_morphism::api::SlackApiReactionsAddRequest;

use crate::slack::client::{build_bot_token, slack_client};
use crate::BotError;

/// Adds an emoji reaction to a message identified by its channel and timestamp.
///
/// See <https://api.slack.com/methods/reactions.add>.
pub async fn add(channel: &str, timestamp: &str, reaction: &str) -> Result<(), BotError> {
    let client = slack_client()?;
    let slack_token = build_bot_token()?;
    let session = client.open_session(&slack_token);

    let add_reaction_request =
        SlackApiReactionsAddRequest::new(channel.into(), reaction.into(), timestamp.into());

    session.reactions_add(&add_reaction_request).await?;
    Ok(())
}
