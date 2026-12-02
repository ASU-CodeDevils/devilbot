use slack_morphism::prelude::{
    SlackApiChatPostEphemeralRequest, SlackApiChatPostMessageRequest,
    SlackApiChatScheduleMessageRequest, SlackApiChatScheduleMessageResponse,
};
use slack_morphism::{
    SlackChannelId, SlackDateTime, SlackMessageContent, SlackUserId, SlackUtcDateTime,
};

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
        "Posting ephemeral message to channel {:?}",
        slack_channel_id
    );

    let request =
        SlackApiChatPostEphemeralRequest::new(slack_channel_id, slack_user_id, message_content);

    session.chat_post_ephemeral(&request).await?;
    Ok(())
}

/// Builds a validated [`SlackApiChatScheduleMessageRequest`] for `chat.scheduleMessage`.
///
/// `post_at_unix_secs` must be a positive Unix epoch timestamp in seconds.
pub fn build_schedule_message_request(
    channel: &str,
    content: SlackMessageContent,
    post_at_unix_secs: i64,
    thread_ts: Option<&str>,
) -> Result<SlackApiChatScheduleMessageRequest, BotError> {
    if channel.trim().is_empty() {
        return Err("Channel ID must not be empty".into());
    }
    if post_at_unix_secs <= 0 {
        return Err("post_at_unix_secs must be a positive Unix timestamp".into());
    }

    let utc_time = SlackUtcDateTime::from_second(post_at_unix_secs)
        .map_err(|err| format!("Invalid Unix timestamp {post_at_unix_secs}: {err}"))?;
    let post_at = SlackDateTime(utc_time);

    let mut request = SlackApiChatScheduleMessageRequest::new(channel.into(), content, post_at);
    if let Some(ts) = thread_ts.filter(|s| !s.trim().is_empty()) {
        request = request.with_thread_ts(ts.into());
    }

    Ok(request)
}

/// Schedules a plain-text message to be posted in `channel` at `post_at_unix_secs` (Unix epoch seconds).
///
/// See <https://api.slack.com/methods/chat.scheduleMessage>.
pub async fn schedule_message(
    text: &str,
    channel: &str,
    post_at_unix_secs: i64,
    is_bot_token: bool,
) -> Result<SlackApiChatScheduleMessageResponse, BotError> {
    let content = SlackMessageContent::new().with_text(text.into());
    schedule_message_with_content(&content, channel, post_at_unix_secs, None, is_bot_token).await
}

/// Schedules rich [`SlackMessageContent`] (such as Block Kit announcements) to be posted in
/// `channel` at `post_at_unix_secs`, optionally inside an existing thread (`thread_ts`).
///
/// See <https://api.slack.com/methods/chat.scheduleMessage>.
pub async fn schedule_message_with_content(
    content: &SlackMessageContent,
    channel: &str,
    post_at_unix_secs: i64,
    thread_ts: Option<&str>,
    is_bot_token: bool,
) -> Result<SlackApiChatScheduleMessageResponse, BotError> {
    let request =
        build_schedule_message_request(channel, content.clone(), post_at_unix_secs, thread_ts)?;
    let client = slack_client()?;
    let slack_token = build_token(is_bot_token)?;
    let session = client.open_session(&slack_token);

    let response = session.chat_schedule_message(&request).await?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_schedule_request_serializes_channel_text_and_post_at() {
        let content = SlackMessageContent::new().with_text("Meeting starts in 15 mins!".into());
        let req = build_schedule_message_request("C30L07P18", content, 1_800_000_000, None)
            .expect("valid request");

        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["channel"], "C30L07P18");
        assert_eq!(json["text"], "Meeting starts in 15 mins!");
        assert_eq!(json["post_at"], 1_800_000_000);
        assert!(json.get("thread_ts").is_none());
    }

    #[test]
    fn build_schedule_request_includes_optional_thread_ts() {
        let content = SlackMessageContent::new().with_text("Reminder".into());
        let req = build_schedule_message_request(
            "C30L07P18",
            content,
            1_800_000_000,
            Some("1645903860.916719"),
        )
        .expect("valid request");

        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["thread_ts"], "1645903860.916719");
    }

    #[test]
    fn build_schedule_request_rejects_empty_channel_or_non_positive_timestamp() {
        let content = SlackMessageContent::new().with_text("Hello".into());
        assert!(build_schedule_message_request("", content.clone(), 1_800_000_000, None).is_err());
        assert!(build_schedule_message_request("C123", content.clone(), 0, None).is_err());
        assert!(build_schedule_message_request("C123", content, -100, None).is_err());
    }
}
