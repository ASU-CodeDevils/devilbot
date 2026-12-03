use crate::{aws, get_env_var, slack, BotError};

pub const BUNS_TABLE_NAME: &str = "BUNS_TABLE_NAME";

/// Increments the buns counter for `user_id` in the DynamoDB buns table.
pub async fn increment_buns(user_id: &str) {
    let buns_table_name = match get_env_var(BUNS_TABLE_NAME) {
        Ok(name) => name,
        Err(err) => {
            log::error!("Cannot increment buns: {}", err);
            return;
        }
    };

    if let Err(err) =
        aws::dynamo::increment_item(&buns_table_name, "user_id", user_id, "buns").await
    {
        log::error!("DynamoDB increment buns error: {}", err);
    }
}

/// Increments the user's buns count and adds a `:buns:` reaction to the triggering message.
pub async fn run(channel: &str, user_id: &str, timestamp: &str) -> Result<(), BotError> {
    increment_buns(user_id).await;

    if let Err(err) = slack::reactions::add(channel, timestamp, "buns").await {
        log::error!("Reaction add error: {}", err);
    }
    Ok(())
}
