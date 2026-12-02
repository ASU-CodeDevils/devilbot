use slack_morphism::api::{
    SlackApiConversationsOpenRequest, SlackApiConversationsOpenResponse,
    SlackApiConversationsRepliesRequest,
};
use slack_morphism::{SlackBasicChannelInfo, SlackChannelId, SlackHistoryMessage, SlackTs};

use crate::slack::client::{build_bot_token, build_token, slack_client};
use crate::BotError;

/// Builds a [`SlackApiConversationsOpenRequest`] for the given user IDs.
pub fn build_open_request(users: Vec<&str>) -> SlackApiConversationsOpenRequest {
    SlackApiConversationsOpenRequest::new().with_users(users.into_iter().map(Into::into).collect())
}

/// Builds a [`SlackApiConversationsRepliesRequest`] for `channel` and `timestamp`.
pub fn build_replies_request(
    channel: &str,
    timestamp: &str,
) -> SlackApiConversationsRepliesRequest {
    let slack_channel: SlackChannelId = channel.into();
    let slack_timestamp: SlackTs = timestamp.into();
    SlackApiConversationsRepliesRequest::new(slack_channel, slack_timestamp)
}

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

    let conversation_open_request = build_open_request(users);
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

    let request = build_replies_request(channel, timestamp);
    let response = session.conversations_replies(&request).await?;
    Ok(response.messages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_open_and_replies_requests() {
        let open_req = build_open_request(vec!["U111", "U222"]);
        assert_eq!(open_req.users.as_ref().unwrap().len(), 2);

        let replies_req = build_replies_request("C_INTROS", "1645903860.916719");
        assert_eq!(replies_req.channel.0, "C_INTROS");
        assert_eq!(replies_req.ts.0, "1645903860.916719");
    }
}
