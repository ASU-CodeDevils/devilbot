use crate::{slack, BotError};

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
    let message = build_welcome_message(user_id);
    slack::chat::post_message(&message, channel, true).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_message_pings_user_and_includes_repo_links() {
        let msg = build_welcome_message("U12345678");
        assert!(msg.contains("<@U12345678>"));
        assert!(msg.contains("https://github.com/ASU-CodeDevils/devilbot"));
        assert!(msg.contains("CONTRIBUTING.md"));
    }
}
