use crate::services::{LiveSlackApi, SlackApi};
use crate::BotError;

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
    send_with(base_message_timestamp, intros_channel_id, &LiveSlackApi).await
}

/// Testable implementation of [`send`] accepting an injected [`SlackApi`].
pub async fn send_with(
    base_message_timestamp: &str,
    intros_channel_id: &str,
    slack: &dyn SlackApi,
) -> Result<(), BotError> {
    for emoji_name in INTRO_REACTION_EMOJIS {
        if let Err(err) = slack
            .add_reaction(intros_channel_id, base_message_timestamp, emoji_name)
            .await
        {
            log::error!("Add reaction '{}' error: {}", emoji_name, err);
        }
    }

    if let Err(err) = slack
        .reply_message(INTRO_REPLY_TEXT, intros_channel_id, base_message_timestamp)
        .await
    {
        log::error!("Chat reply error: {}", err);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mocks::MockSlackApi;

    #[tokio::test]
    async fn adds_all_intro_emojis_and_replies_in_thread() {
        let slack = MockSlackApi::default();
        send_with("111.222", "C_INTROS", &slack).await.unwrap();

        let reactions = slack.reactions_added.lock().unwrap();
        assert_eq!(reactions.len(), INTRO_REACTION_EMOJIS.len());
        for (i, emoji) in INTRO_REACTION_EMOJIS.iter().enumerate() {
            assert_eq!(
                reactions[i],
                ("C_INTROS".into(), "111.222".into(), (*emoji).into())
            );
        }

        let replies = slack.replies_sent.lock().unwrap();
        assert_eq!(
            replies.as_slice(),
            &[(INTRO_REPLY_TEXT.into(), "C_INTROS".into(), "111.222".into())]
        );
    }

    #[tokio::test]
    async fn handles_reaction_and_reply_errors_gracefully() {
        let slack = MockSlackApi {
            fail_add_reaction: true,
            fail_reply: true,
            ..Default::default()
        };
        send_with("111.222", "C_INTROS", &slack).await.unwrap();
    }
}
