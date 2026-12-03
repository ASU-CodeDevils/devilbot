use crate::aws::dynamo::{format_leaderboard, top_entries, LeaderboardEntry};
use crate::{aws, get_env_var, slack, BotError};

/// Environment variable storing the DynamoDB bounty points table name.
pub const BOUNTY_TABLE_NAME: &str = "BOUNTY_TABLE_NAME";

/// DynamoDB attribute name storing each user's total bounty points.
pub const BOUNTY_POINTS_ATTR: &str = "points";

/// Maximum number of users displayed on the bounty leaderboard.
pub const BOUNTY_LEADERBOARD_LIMIT: usize = 5;

/// Scans the DynamoDB bounty points table, picks the top 5 users by `points`,
/// resolves user IDs to canonical Slack display names (falling back to the raw
/// key if an entry already stores a plain display name), and formats the
/// Slack leaderboard response.
pub async fn leaderboard() -> Result<String, BotError> {
    let table_name = get_env_var(BOUNTY_TABLE_NAME)?;
    let entries = aws::dynamo::scan_leaderboard(&table_name, "user_id", BOUNTY_POINTS_ATTR).await?;
    let top = top_entries(entries, BOUNTY_LEADERBOARD_LIMIT);

    let top_ids: Vec<String> = top.iter().map(|entry| entry.user_id.clone()).collect();
    let canonical_names = slack::users::resolve_canonical_names(&top_ids).await;

    Ok(render_bounty_leaderboard(&top, |id| {
        canonical_names
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }))
}

/// Renders a pre-sorted slice of [`LeaderboardEntry`] items into the `/bounty`
/// Slack leaderboard message using `resolve_name` to map user IDs to display names.
pub fn render_bounty_leaderboard<F>(entries: &[LeaderboardEntry], resolve_name: F) -> String
where
    F: Fn(&str) -> String,
{
    let resolved: Vec<(String, u64)> = entries
        .iter()
        .map(|entry| (resolve_name(&entry.user_id), entry.score))
        .collect();
    format_leaderboard(
        ":trophy: *Top 5 Bounty Points Leaderboard*",
        "pts",
        &resolved,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn renders_top_bounty_leaderboard_with_canonical_names() {
        let entries = vec![
            LeaderboardEntry {
                user_id: "W111".into(),
                score: 250,
            },
            LeaderboardEntry {
                user_id: "W222".into(),
                score: 175,
            },
        ];
        let names = HashMap::from([("W111", "Sparky"), ("W222", "Devil")]);

        let output = render_bounty_leaderboard(&entries, |id| {
            names
                .get(id)
                .map(|s| (*s).to_string())
                .unwrap_or_else(|| id.to_string())
        });

        assert_eq!(
            output,
            ":trophy: *Top 5 Bounty Points Leaderboard*\n1. Sparky — 250 pts\n2. Devil — 175 pts"
        );
    }

    #[test]
    fn renders_empty_bounty_leaderboard_cleanly() {
        let output = render_bounty_leaderboard(&[], |id| id.to_string());
        assert!(output.contains("Top 5 Bounty Points Leaderboard"));
        assert!(output.contains("No entries recorded yet!"));
    }
}
