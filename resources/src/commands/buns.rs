use crate::services::{DynamoStore, LiveDynamoStore, LiveSlackApi, SlackApi};
use crate::{get_env_var, BotError};

pub const BUNS_TABLE_NAME: &str = "BUNS_TABLE_NAME";

/// Increments the buns counter for `user_id` in the DynamoDB buns table.
pub async fn increment_buns(user_id: &str) {
    let table_name = get_env_var(BUNS_TABLE_NAME).ok();
    increment_buns_with(table_name.as_deref(), user_id, &LiveDynamoStore).await;
}

/// Testable implementation of [`increment_buns`] accepting an explicit table name and [`DynamoStore`].
pub async fn increment_buns_with(
    table_name: Option<&str>,
    user_id: &str,
    dynamo: &dyn DynamoStore,
) {
    let Some(table) = table_name.filter(|name| !name.is_empty()) else {
        log::error!("Cannot increment buns: {} not configured", BUNS_TABLE_NAME);
        return;
    };

    if let Err(err) = dynamo
        .increment_item(table, "user_id", user_id, "buns")
        .await
    {
        log::error!("DynamoDB increment buns error: {}", err);
    }
}

/// Increments the user's buns count and adds a `:buns:` reaction to the triggering message.
pub async fn run(channel: &str, user_id: &str, timestamp: &str) -> Result<(), BotError> {
    let table_name = get_env_var(BUNS_TABLE_NAME).ok();
    run_with(
        channel,
        user_id,
        timestamp,
        table_name.as_deref(),
        &LiveSlackApi,
        &LiveDynamoStore,
    )
    .await
}

/// Testable implementation of [`run`] accepting injected [`SlackApi`] and [`DynamoStore`].
pub async fn run_with(
    channel: &str,
    user_id: &str,
    timestamp: &str,
    table_name: Option<&str>,
    slack: &dyn SlackApi,
    dynamo: &dyn DynamoStore,
) -> Result<(), BotError> {
    increment_buns_with(table_name, user_id, dynamo).await;

    if let Err(err) = slack.add_reaction(channel, timestamp, "buns").await {
        log::error!("Reaction add error: {}", err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mocks::{MockDynamoStore, MockSlackApi};

    #[tokio::test]
    async fn increments_buns_and_adds_reaction() {
        let slack = MockSlackApi::default();
        let dynamo = MockDynamoStore::default();

        run_with(
            "C123",
            "U456",
            "123.456",
            Some("buns-table"),
            &slack,
            &dynamo,
        )
        .await
        .unwrap();

        assert_eq!(
            dynamo.increments.lock().unwrap().as_slice(),
            &[(
                "buns-table".into(),
                "user_id".into(),
                "U456".into(),
                "buns".into()
            )]
        );
        assert_eq!(
            slack.reactions_added.lock().unwrap().as_slice(),
            &[("C123".into(), "123.456".into(), "buns".into())]
        );
    }

    #[tokio::test]
    async fn skips_dynamo_when_table_missing_and_still_adds_reaction() {
        let slack = MockSlackApi::default();
        let dynamo = MockDynamoStore::default();

        run_with("C123", "U456", "123.456", None, &slack, &dynamo)
            .await
            .unwrap();

        assert!(dynamo.increments.lock().unwrap().is_empty());
        assert_eq!(slack.reactions_added.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn tolerates_dynamo_and_slack_failures() {
        let slack = MockSlackApi {
            fail_add_reaction: true,
            ..Default::default()
        };
        let dynamo = MockDynamoStore {
            fail_increment: true,
            ..Default::default()
        };

        run_with(
            "C123",
            "U456",
            "123.456",
            Some("buns-table"),
            &slack,
            &dynamo,
        )
        .await
        .unwrap();
    }
}
