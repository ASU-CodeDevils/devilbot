use crate::aws::dynamo::{format_leaderboard, top_entries, LeaderboardEntry};
use crate::{aws, get_env_var, slack, BotError};

pub const BUNS_TABLE_NAME: &str = "BUNS_TABLE_NAME";
pub const BUNS_LEADERBOARD_LIMIT: usize = 5;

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

/// Scans the DynamoDB buns table, picks the top 5 users by `buns` count,
/// resolves each user ID to a canonical Slack name via `users.info` (#30),
/// and formats the Slack leaderboard response message.
pub async fn leaderboard() -> Result<String, BotError> {
    let table_name = get_env_var(BUNS_TABLE_NAME)?;
    let entries = aws::dynamo::scan_leaderboard(&table_name, "user_id", "buns").await?;
    let top = top_entries(entries, BUNS_LEADERBOARD_LIMIT);

    let top_ids: Vec<String> = top.iter().map(|entry| entry.user_id.clone()).collect();
    let canonical_names = slack::users::resolve_canonical_names(&top_ids).await;

    Ok(render_buns_leaderboard(&top, |id| {
        canonical_names
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }))
}

/// Renders a pre-sorted list of [`LeaderboardEntry`] items into the `/buns`
/// Slack leaderboard message using `resolve_name` to map user IDs to display names.
pub fn render_buns_leaderboard<F>(entries: &[LeaderboardEntry], resolve_name: F) -> String
where
    F: Fn(&str) -> String,
{
    let resolved: Vec<(String, u64)> = entries
        .iter()
        .map(|entry| (resolve_name(&entry.user_id), entry.score))
        .collect();
    format_leaderboard(":buns: *Top 5 Buns Leaderboard*", "buns", &resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn renders_top_buns_leaderboard_with_canonical_names() {
        let entries = vec![
            LeaderboardEntry {
                user_id: "W111".into(),
                score: 18,
            },
            LeaderboardEntry {
                user_id: "W222".into(),
                score: 9,
            },
        ];
        let names = HashMap::from([("W111", "Rhett"), ("W222", "Jason")]);

        let output = render_buns_leaderboard(&entries, |id| {
            names
                .get(id)
                .map(|s| (*s).to_string())
                .unwrap_or_else(|| id.to_string())
        });

        assert_eq!(
            output,
            ":buns: *Top 5 Buns Leaderboard*\n1. Rhett — 18 buns\n2. Jason — 9 buns"
        );
    }
}
