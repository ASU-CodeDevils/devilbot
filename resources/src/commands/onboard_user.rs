use slack_morphism::blocks::{
    SlackBlock, SlackBlockMarkDownText, SlackBlockPlainText, SlackDividerBlock, SlackHeaderBlock,
    SlackSectionBlock,
};
use slack_morphism::SlackMessageContent;

use crate::{slack, BotError};

/// Sends onboarding direct messages to a newly joined Slack member:
/// 1. A rich Block Kit welcome message from DevilBot (using the bot token).
/// 2. A personal welcome message from the CodeDevils president (using the user token).
pub async fn run(username: &str, first_name: &str) -> Result<(), BotError> {
    let users = vec![username];

    // Open a direct message channel between DevilBot and the new user
    let bot_conversation = slack::conversations::open(users.clone(), true).await?;
    let bot_channel_id = bot_conversation.channel.id.to_string();
    log::info!("Bot Channel Id: {}", bot_channel_id);

    let bot_content =
        SlackMessageContent::new().with_blocks(build_bot_slack_block_message(first_name));
    if let Err(err) =
        slack::chat::post_message_with_content(&bot_content, &bot_channel_id, true).await
    {
        log::error!("Bot onboarding chat post error: {}", err);
    }

    // Open a direct message channel between the user token owner and the new user
    let user_conversation = slack::conversations::open(users, false).await?;
    let user_channel_id = user_conversation.channel.id.to_string();
    log::info!("User Channel Id: {}", user_channel_id);

    let personal_message = build_personal_welcome_message(first_name);
    if let Err(err) = slack::chat::post_message(&personal_message, &user_channel_id, false).await {
        log::error!("User onboarding chat post error: {}", err);
    }

    Ok(())
}

/// Formats the personal welcome message sent to a newly joined member.
pub fn build_personal_welcome_message(first_name: &str) -> String {
    format!(
        "Hey {} welcome to CodeDevils! I am Rhett, the \
President of the organization. Go ahead and introduce yourself over in <#CMGU8033K> and \
I look forward to seeing you in <#C2N5P84BD> soon! :partywizard:",
        first_name
    )
}

/// Builds the Slack Block Kit layout for DevilBot's onboarding message.
pub fn build_bot_slack_block_message(first_name: &str) -> Vec<SlackBlock> {
    let divider: SlackBlock = SlackDividerBlock::new().into();

    vec![
        SlackHeaderBlock::new(
            SlackBlockPlainText::new(format!(
                ":alert: Hey! Welcome to CodeDevils {} :alert:",
                first_name
            ))
            .into(),
        )
        .into(),
        divider.clone(),
        plain_text_section(
            "I am DevilBot, the official SlackBot for CodeDevils. I am here to welcome you, and to give you some information about who we are.",
        ),
        divider.clone(),
        plain_text_section(
            "First, if you are reading this in your email, get the Slack App on mobile and/or desktop. You don't want to miss anything!",
        ),
        divider.clone(),
        markdown_section(
            "We have meetings every other Wednesday at 6:30 PM MST over Zoom during the Fall and Spring semesters. Links for these meetings get posted to the <#C30L07P18> channel along with other announcements.",
        ),
        markdown_section(
            "Our President is Rhett Harrison <@WGJRL9NJD>. He should be messaging you right now as well. If you have any questions, he is a great person to start with. He may not know the answer, but he can connect you with the person who does.",
        ),
        divider,
        markdown_section(
            "Lastly, we have a discord server for you to join. Join here! https://discord.gg/xG4VnS2hfZ",
        ),
    ]
}

fn plain_text_section(text: &str) -> SlackBlock {
    SlackSectionBlock::new()
        .with_text(SlackBlockPlainText::new(text.to_string()).into())
        .into()
}

fn markdown_section(text: &str) -> SlackBlock {
    SlackSectionBlock::new()
        .with_text(SlackBlockMarkDownText::new(text.to_string()).into())
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_expected_onboarding_blocks() {
        let blocks = build_bot_slack_block_message("Sparky");
        // Header + 4 dividers + 5 sections = 10 blocks
        assert_eq!(blocks.len(), 10);
        let serialized = serde_json::to_string(&blocks).unwrap();
        assert!(serialized.contains("Welcome to CodeDevils Sparky"));
        assert!(serialized.contains("https://discord.gg/xG4VnS2hfZ"));
    }

    #[test]
    fn formats_personal_welcome_message() {
        let msg = build_personal_welcome_message("Sparky");
        assert!(msg.starts_with("Hey Sparky welcome to CodeDevils!"));
        assert!(msg.ends_with(":partywizard:"));
    }
}
