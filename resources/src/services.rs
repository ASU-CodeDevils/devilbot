use async_trait::async_trait;
use slack_morphism::{SlackHistoryMessage, SlackMessageContent};

use crate::{aws, get_env_var, is_development, slack, BotError};

/// Runtime configuration resolved from environment variables.
///
/// Injecting [`BotConfig`] into handlers lets unit tests verify all branching
/// paths deterministically without mutating process-global environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotConfig {
    pub is_development: bool,
    pub test_channel_id: String,
    pub intros_channel_id: Option<String>,
    pub buns_table_name: Option<String>,
    pub devilbot_dev_channel_id: Option<String>,
    pub discord_public_key: Option<String>,
}

impl BotConfig {
    /// Loads [`BotConfig`] from the current process environment.
    pub fn from_env() -> Self {
        Self {
            is_development: is_development(),
            test_channel_id: get_env_var("TEST_CHANNEL_ID").unwrap_or_default(),
            intros_channel_id: get_env_var("INTROS_CHANNEL_ID").ok(),
            buns_table_name: get_env_var("BUNS_TABLE_NAME").ok(),
            devilbot_dev_channel_id: get_env_var("DEVILBOT_DEV_CHANNEL_ID").ok(),
            discord_public_key: get_env_var(crate::discord::interactions::DISCORD_PUBLIC_KEY).ok(),
        }
    }
}

/// Abstraction over Slack Web API calls used by commands and event handlers.
#[async_trait]
pub trait SlackApi: Send + Sync {
    async fn post_message(
        &self,
        text: &str,
        channel: &str,
        is_bot_token: bool,
    ) -> Result<(), BotError>;

    async fn post_message_with_content(
        &self,
        content: &SlackMessageContent,
        channel: &str,
        is_bot_token: bool,
    ) -> Result<(), BotError>;

    async fn reply_message(
        &self,
        text: &str,
        channel: &str,
        thread_timestamp: &str,
    ) -> Result<(), BotError>;

    async fn post_ephemeral_message(
        &self,
        channel: &str,
        user: &str,
        text: &str,
    ) -> Result<(), BotError>;

    async fn open_conversation(
        &self,
        users: Vec<&str>,
        is_bot_token: bool,
    ) -> Result<String, BotError>;

    async fn get_replies(
        &self,
        channel: &str,
        timestamp: &str,
    ) -> Result<Vec<SlackHistoryMessage>, BotError>;

    async fn add_reaction(
        &self,
        channel: &str,
        timestamp: &str,
        reaction: &str,
    ) -> Result<(), BotError>;
}

/// Abstraction over DynamoDB persistence operations.
#[async_trait]
pub trait DynamoStore: Send + Sync {
    async fn increment_item(
        &self,
        table_name: &str,
        key: &str,
        user_id: &str,
        item_name: &str,
    ) -> Result<(), BotError>;
}

/// Production [`SlackApi`] implementation backed by `slack-morphism`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveSlackApi;

#[async_trait]
impl SlackApi for LiveSlackApi {
    async fn post_message(
        &self,
        text: &str,
        channel: &str,
        is_bot_token: bool,
    ) -> Result<(), BotError> {
        slack::chat::post_message(text, channel, is_bot_token).await
    }

    async fn post_message_with_content(
        &self,
        content: &SlackMessageContent,
        channel: &str,
        is_bot_token: bool,
    ) -> Result<(), BotError> {
        slack::chat::post_message_with_content(content, channel, is_bot_token).await
    }

    async fn reply_message(
        &self,
        text: &str,
        channel: &str,
        thread_timestamp: &str,
    ) -> Result<(), BotError> {
        slack::chat::reply_message(text, channel, thread_timestamp).await
    }

    async fn post_ephemeral_message(
        &self,
        channel: &str,
        user: &str,
        text: &str,
    ) -> Result<(), BotError> {
        slack::chat::post_ephemeral_message(channel, user, text).await
    }

    async fn open_conversation(
        &self,
        users: Vec<&str>,
        is_bot_token: bool,
    ) -> Result<String, BotError> {
        let resp = slack::conversations::open(users, is_bot_token).await?;
        Ok(resp.channel.id.to_string())
    }

    async fn get_replies(
        &self,
        channel: &str,
        timestamp: &str,
    ) -> Result<Vec<SlackHistoryMessage>, BotError> {
        slack::conversations::get_replies(channel, timestamp).await
    }

    async fn add_reaction(
        &self,
        channel: &str,
        timestamp: &str,
        reaction: &str,
    ) -> Result<(), BotError> {
        slack::reactions::add(channel, timestamp, reaction).await
    }
}

/// Production [`DynamoStore`] implementation backed by AWS SDK DynamoDB.
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveDynamoStore;

#[async_trait]
impl DynamoStore for LiveDynamoStore {
    async fn increment_item(
        &self,
        table_name: &str,
        key: &str,
        user_id: &str,
        item_name: &str,
    ) -> Result<(), BotError> {
        aws::dynamo::increment_item(table_name, key, user_id, item_name).await
    }
}

#[cfg(test)]
pub mod mocks {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, Default)]
    pub struct MockSlackApi {
        pub posted_messages: Mutex<Vec<(String, String, bool)>>,
        pub posted_contents: Mutex<Vec<(SlackMessageContent, String, bool)>>,
        pub replies_sent: Mutex<Vec<(String, String, String)>>,
        pub ephemeral_sent: Mutex<Vec<(String, String, String)>>,
        pub opened_conversations: Mutex<Vec<(Vec<String>, bool)>>,
        pub reactions_added: Mutex<Vec<(String, String, String)>>,
        pub canned_replies: Mutex<Vec<SlackHistoryMessage>>,
        pub fail_post_message: bool,
        pub fail_post_content: bool,
        pub fail_reply: bool,
        pub fail_open_conversation: bool,
        pub fail_get_replies: bool,
        pub fail_add_reaction: bool,
    }

    #[async_trait]
    impl SlackApi for MockSlackApi {
        async fn post_message(
            &self,
            text: &str,
            channel: &str,
            is_bot_token: bool,
        ) -> Result<(), BotError> {
            if self.fail_post_message {
                return Err("mock post_message failure".into());
            }
            self.posted_messages.lock().unwrap().push((
                text.to_string(),
                channel.to_string(),
                is_bot_token,
            ));
            Ok(())
        }

        async fn post_message_with_content(
            &self,
            content: &SlackMessageContent,
            channel: &str,
            is_bot_token: bool,
        ) -> Result<(), BotError> {
            if self.fail_post_content {
                return Err("mock post_message_with_content failure".into());
            }
            self.posted_contents.lock().unwrap().push((
                content.clone(),
                channel.to_string(),
                is_bot_token,
            ));
            Ok(())
        }

        async fn reply_message(
            &self,
            text: &str,
            channel: &str,
            thread_timestamp: &str,
        ) -> Result<(), BotError> {
            if self.fail_reply {
                return Err("mock reply_message failure".into());
            }
            self.replies_sent.lock().unwrap().push((
                text.to_string(),
                channel.to_string(),
                thread_timestamp.to_string(),
            ));
            Ok(())
        }

        async fn post_ephemeral_message(
            &self,
            channel: &str,
            user: &str,
            text: &str,
        ) -> Result<(), BotError> {
            self.ephemeral_sent.lock().unwrap().push((
                channel.to_string(),
                user.to_string(),
                text.to_string(),
            ));
            Ok(())
        }

        async fn open_conversation(
            &self,
            users: Vec<&str>,
            is_bot_token: bool,
        ) -> Result<String, BotError> {
            if self.fail_open_conversation {
                return Err("mock open_conversation failure".into());
            }
            let owned: Vec<String> = users.into_iter().map(ToOwned::to_owned).collect();
            self.opened_conversations
                .lock()
                .unwrap()
                .push((owned, is_bot_token));
            Ok(if is_bot_token {
                "D_BOT_DM".to_string()
            } else {
                "D_USER_DM".to_string()
            })
        }

        async fn get_replies(
            &self,
            _channel: &str,
            _timestamp: &str,
        ) -> Result<Vec<SlackHistoryMessage>, BotError> {
            if self.fail_get_replies {
                return Err("mock get_replies failure".into());
            }
            Ok(self.canned_replies.lock().unwrap().clone())
        }

        async fn add_reaction(
            &self,
            channel: &str,
            timestamp: &str,
            reaction: &str,
        ) -> Result<(), BotError> {
            if self.fail_add_reaction {
                return Err("mock add_reaction failure".into());
            }
            self.reactions_added.lock().unwrap().push((
                channel.to_string(),
                timestamp.to_string(),
                reaction.to_string(),
            ));
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    pub struct MockDynamoStore {
        pub increments: Mutex<Vec<(String, String, String, String)>>,
        pub fail_increment: bool,
    }

    #[async_trait]
    impl DynamoStore for MockDynamoStore {
        async fn increment_item(
            &self,
            table_name: &str,
            key: &str,
            user_id: &str,
            item_name: &str,
        ) -> Result<(), BotError> {
            if self.fail_increment {
                return Err("mock increment_item failure".into());
            }
            self.increments.lock().unwrap().push((
                table_name.to_string(),
                key.to_string(),
                user_id.to_string(),
                item_name.to_string(),
            ));
            Ok(())
        }
    }

    pub fn prod_config() -> BotConfig {
        BotConfig {
            is_development: false,
            test_channel_id: "C_TEST".to_string(),
            intros_channel_id: Some("C_INTROS".to_string()),
            buns_table_name: Some("buns-table".to_string()),
            devilbot_dev_channel_id: Some("C_DEVILBOT_DEV".to_string()),
            discord_public_key: None,
        }
    }

    pub fn dev_config() -> BotConfig {
        BotConfig {
            is_development: true,
            test_channel_id: "C_TEST".to_string(),
            intros_channel_id: Some("C_INTROS".to_string()),
            buns_table_name: Some("buns-table".to_string()),
            devilbot_dev_channel_id: Some("C_DEVILBOT_DEV".to_string()),
            discord_public_key: None,
        }
    }
}
