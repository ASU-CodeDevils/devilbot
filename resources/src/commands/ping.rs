use crate::services::{LiveSlackApi, SlackApi};

/// Responds with `"pong"` in `channel` when a message contains `"ping"`.
///
/// Serves as a minimal example command for contributors adding new commands.
pub async fn run(channel: &str) {
    run_with(channel, &LiveSlackApi).await;
}

/// Testable implementation of [`run`] accepting an injected [`SlackApi`].
pub async fn run_with(channel: &str, slack: &dyn SlackApi) {
    if let Err(err) = slack.post_message("pong", channel, true).await {
        log::error!("Failed to send ping response: {}", err);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mocks::MockSlackApi;

    #[tokio::test]
    async fn posts_pong_with_bot_token() {
        let slack = MockSlackApi::default();
        run_with("C123", &slack).await;
        let posted = slack.posted_messages.lock().unwrap();
        assert_eq!(posted.as_slice(), &[("pong".into(), "C123".into(), true)]);
    }

    #[tokio::test]
    async fn handles_slack_error_without_panicking() {
        let slack = MockSlackApi {
            fail_post_message: true,
            ..Default::default()
        };
        run_with("C123", &slack).await;
        assert!(slack.posted_messages.lock().unwrap().is_empty());
    }
}
