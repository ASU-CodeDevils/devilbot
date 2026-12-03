use slack_morphism::prelude::{
    SlackApiChatPostEphemeralRequest, SlackApiChatPostMessageRequest,
    SlackApiChatScheduleMessageRequest, SlackApiChatScheduleMessageResponse,
};
use slack_morphism::{
    SlackChannelId, SlackDateTime, SlackMessageContent, SlackUserId, SlackUtcDateTime,
};

use crate::slack::client::{build_bot_token, build_token, slack_client};
use crate::BotError;

/// Builds a [`SlackApiChatPostMessageRequest`] from channel and content.
pub fn build_post_message_request(
    content: &SlackMessageContent,
    channel: &str,
) -> SlackApiChatPostMessageRequest {
    SlackApiChatPostMessageRequest::new(channel.into(), content.clone())
}

/// Builds a threaded [`SlackApiChatPostMessageRequest`] replying to `thread_timestamp`.
pub fn build_reply_message_request(
    text: &str,
    channel: &str,
    thread_timestamp: &str,
) -> SlackApiChatPostMessageRequest {
    SlackApiChatPostMessageRequest::new(
        channel.into(),
        SlackMessageContent::new().with_text(text.into()),
    )
    .with_thread_ts(thread_timestamp.into())
}

/// Builds a [`SlackApiChatPostEphemeralRequest`] visible only to `user` in `channel`.
pub fn build_ephemeral_message_request(
    channel: &str,
    user: &str,
    text: &str,
) -> SlackApiChatPostEphemeralRequest {
    let message_content = SlackMessageContent::new().with_text(text.into());
    SlackApiChatPostEphemeralRequest::new(
        SlackChannelId(channel.to_string()),
        SlackUserId(user.to_string()),
        message_content,
    )
}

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

    let post_chat_request = build_reply_message_request(text, channel, thread_timestamp);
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

    let post_chat_request = build_post_message_request(content, channel);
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

    log::debug!("Posting ephemeral message to channel {}", channel);

    let request = build_ephemeral_message_request(channel, user, text);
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
    fn builds_post_reply_and_ephemeral_requests() {
        let content = SlackMessageContent::new().with_text("pong".into());
        let post_req = build_post_message_request(&content, "C123");
        let post_json = serde_json::to_value(&post_req).unwrap();
        assert_eq!(post_json["channel"], "C123");
        assert_eq!(post_json["text"], "pong");

        let reply_req = build_reply_message_request("Welcome!", "C_INTROS", "123.456");
        let reply_json = serde_json::to_value(&reply_req).unwrap();
        assert_eq!(reply_json["channel"], "C_INTROS");
        assert_eq!(reply_json["thread_ts"], "123.456");

        let eph_req = build_ephemeral_message_request("C123", "U999", "Only for you");
        let eph_json = serde_json::to_value(&eph_req).unwrap();
        assert_eq!(eph_json["channel"], "C123");
        assert_eq!(eph_json["user"], "U999");
        assert_eq!(eph_json["text"], "Only for you");
    }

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
