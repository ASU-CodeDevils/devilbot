use slack_morphism::prelude::{SlackApiChatPostEphemeralRequest, SlackApiChatPostMessageRequest};
use slack_morphism::{SlackChannelId, SlackMessageContent, SlackUserId};

use crate::slack::client::{build_bot_token, build_token, slack_client};
use crate::BotError;

/// Posts a plain-text message to the specified Slack channel.
///
/// See <https://api.slack.com/methods/chat.postMessage>.
pub async fn post_message(text: &str, channel: &str, is_bot_token: bool) -> Result<(), BotError> {
    let content = SlackMessageContent::new().with_text(text.into());
    post_message_with_content(&content, channel, is_bot_token).await
}

/// Posts a threaded reply to a message in the specified Slack channel using the bot token.
///
/// See <https://api.slack.com/methods/chat.postMessage>.
pub async fn reply_message(
    text: &str,
    channel: &str,
    thread_timestamp: &str,
) -> Result<(), BotError> {
    let client = slack_client()?;
    let slack_token = build_bot_token()?;
    let session = client.open_session(&slack_token);

    let post_chat_request = SlackApiChatPostMessageRequest::new(
        channel.into(),
        SlackMessageContent::new().with_text(text.into()),
    )
    .with_thread_ts(thread_timestamp.into());

    session.chat_post_message(&post_chat_request).await?;
    Ok(())
}

/// Posts rich [`SlackMessageContent`] (such as Block Kit blocks) to the specified Slack channel.
///
/// See <https://api.slack.com/methods/chat.postMessage>.
pub async fn post_message_with_content(
    content: &SlackMessageContent,
    channel: &str,
    is_bot_token: bool,
) -> Result<(), BotError> {
    let client = slack_client()?;
    let slack_token = build_token(is_bot_token)?;
    let session = client.open_session(&slack_token);

    let post_chat_request = SlackApiChatPostMessageRequest::new(channel.into(), content.clone());

    session.chat_post_message(&post_chat_request).await?;
    Ok(())
}

/// Posts an ephemeral message visible only to `user` in `channel`.
///
/// See <https://api.slack.com/methods/chat.postEphemeral>.
pub async fn post_ephemeral_message(channel: &str, user: &str, text: &str) -> Result<(), BotError> {
    let client = slack_client()?;
    let slack_token = build_bot_token()?;
    let session = client.open_session(&slack_token);

    let message_content = SlackMessageContent::new().with_text(text.into());
    let slack_channel_id = SlackChannelId(channel.to_string());
    let slack_user_id = SlackUserId(user.to_string());

    log::debug!(
        "Posting ephemeral message to channel {:?} for user {:?}",
        slack_channel_id,
        slack_user_id
    );

    let request =
        SlackApiChatPostEphemeralRequest::new(slack_channel_id, slack_user_id, message_content);

    session.chat_post_ephemeral(&request).await?;
    Ok(())
}
