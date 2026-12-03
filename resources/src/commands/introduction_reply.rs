use crate::{slack, BotError};

/// Welcome emoji reactions added to new member introductions in `#intros`.
pub const INTRO_REACTION_EMOJIS: &[&str] = &[
    "codedevils_rainbow_fast",
    "partywizard",
    "pogfish-pogging",
    "meow_code",
    "fork",
    "forks",
];

/// Reply message posted in `#intros` threads to greet new members.
pub const INTRO_REPLY_TEXT: &str = "Hey welcome to CodeDevils I am DevilBot! :partywizard: \
If you are looking to learn more about programming, I am an official CodeDevils project \
that can be worked on!";

/// Reacts to an introduction post with welcome emojis and replies in its thread.
pub async fn send(base_message_timestamp: &str, intros_channel_id: &str) -> Result<(), BotError> {
    for emoji_name in INTRO_REACTION_EMOJIS {
        if let Err(err) =
            slack::reactions::add(intros_channel_id, base_message_timestamp, emoji_name).await
        {
            log::error!("Add reaction '{}' error: {}", emoji_name, err);
        }
    }

    if let Err(err) =
        slack::chat::reply_message(INTRO_REPLY_TEXT, intros_channel_id, base_message_timestamp)
            .await
    {
        log::error!("Chat reply error: {}", err);
    }

    Ok(())
}
