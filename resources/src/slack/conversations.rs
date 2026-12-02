use slack_morphism::api::{
    SlackApiConversationsOpenRequest, SlackApiConversationsOpenResponse,
    SlackApiConversationsRepliesRequest,
};
use slack_morphism::{SlackBasicChannelInfo, SlackChannelId, SlackHistoryMessage, SlackTs};

use crate::slack::client::{build_bot_token, build_token, slack_client};
use crate::BotError;

/// Opens or resumes a direct message or multi-person direct message conversation.
///
/// See <https://api.slack.com/methods/conversations.open>.
pub async fn open(
    users: Vec<&str>,
    is_bot_token: bool,
) -> Result<SlackApiConversationsOpenResponse<SlackBasicChannelInfo>, BotError> {
    let client = slack_client()?;
    let slack_token = build_token(is_bot_token)?;
    let session = client.open_session(&slack_token);

    let conversation_open_request = SlackApiConversationsOpenRequest::new()
        .with_users(users.into_iter().map(Into::into).collect());

    let response = session
        .conversations_open(&conversation_open_request)
        .await?;
    Ok(response)
}

/// Retrieves a thread of messages posted to a conversation.
///
/// See <https://api.slack.com/methods/conversations.replies>.
pub async fn get_replies(
    channel: &str,
    timestamp: &str,
) -> Result<Vec<SlackHistoryMessage>, BotError> {
    let client = slack_client()?;
    let slack_token = build_bot_token()?;
    let session = client.open_session(&slack_token);

    let slack_channel: SlackChannelId = channel.into();
    let slack_timestamp: SlackTs = timestamp.into();

    let request = SlackApiConversationsRepliesRequest::new(slack_channel, slack_timestamp);
    let response = session.conversations_replies(&request).await?;
    Ok(response.messages)
}
