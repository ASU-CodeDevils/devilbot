use crate::services::{LiveSlackApi, SlackApi};
use crate::BotError;

/// Builds the onboarding welcome message posted in the DevilBot Dev channel,
/// mentioning `user_id` so they receive a notification.
pub fn build_welcome_message(user_id: &str) -> String {
    format!(
        "Welcome to the DevilBot Dev channel, <@{user_id}>! :partywizard:\n\
Here's how to get started contributing to DevilBot:\n\
• Repository: <https://github.com/ASU-CodeDevils/devilbot|ASU-CodeDevils/devilbot>\n\
• Setup Guide: Follow the README to install Rust, Node.js, AWS CLI, and AWS CDK.\n\
• Contribution Guidelines: Check `CONTRIBUTING.md` for our branching & PR workflow.\n\
• First Task: Grab a `good first issue` or try the onboarding tutorial issue (#17) and test in <#C0351GJ62Q0>.\n\
Feel free to ask any questions right here!"
    )
}

/// Sends the DevilBot Dev onboarding welcome message to `channel` pinging `user_id`.
pub async fn send(channel: &str, user_id: &str) -> Result<(), BotError> {
    send_with(channel, user_id, &LiveSlackApi).await
}

/// Testable implementation of [`send`] accepting an injected [`SlackApi`].
pub async fn send_with(channel: &str, user_id: &str, slack: &dyn SlackApi) -> Result<(), BotError> {
    let message = build_welcome_message(user_id);
    slack.post_message(&message, channel, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mocks::MockSlackApi;

    #[test]
    fn welcome_message_pings_user_and_includes_repo_links() {
        let msg = build_welcome_message("U12345678");
        assert!(msg.contains("<@U12345678>"));
        assert!(msg.contains("https://github.com/ASU-CodeDevils/devilbot"));
        assert!(msg.contains("CONTRIBUTING.md"));
    }

    #[tokio::test]
    async fn send_with_posts_welcome_message_via_bot_token() {
        let slack = MockSlackApi::default();
        send_with("CDEV12345", "U12345678", &slack).await.unwrap();
        let posted = slack.posted_messages.lock().unwrap();
        assert_eq!(posted.len(), 1);
        assert_eq!(posted[0].1, "CDEV12345");
        assert!(posted[0].2);
        assert!(posted[0].0.contains("<@U12345678>"));
    }
}
