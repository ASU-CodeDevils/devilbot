use std::collections::HashMap;

use aws_config::BehaviorVersion;
use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_dynamodb::Client;
use tokio::sync::OnceCell;

use crate::BotError;

static DYNAMO_CLIENT: OnceCell<Client> = OnceCell::const_new();

/// A single user score entry read from a DynamoDB leaderboard table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardEntry {
    pub user_id: String,
    pub score: u64,
}

/// Returns a lazily initialized, shared AWS DynamoDB client.
pub async fn client() -> &'static Client {
    DYNAMO_CLIENT
        .get_or_init(|| async {
            let shared_config = aws_config::load_defaults(BehaviorVersion::latest()).await;
            Client::new(&shared_config)
        })
        .await
}

/// DynamoDB update expression used by [`increment_item`] to atomically add 1.
pub const INCREMENT_UPDATE_EXPRESSION: &str = "ADD #item :value";

/// Builds the DynamoDB key attribute value for a string partition key.
pub fn string_attr(value: &str) -> AttributeValue {
    AttributeValue::S(value.to_string())
}

/// Builds a DynamoDB numeric attribute value for an integer delta.
pub fn number_attr(value: u64) -> AttributeValue {
    AttributeValue::N(value.to_string())
}

/// Atomically increments a numeric `item_name` attribute for `user_id` in the
/// specified AWS DynamoDB table.
///
/// DynamoDB's `ADD` action automatically initializes the attribute to `1` if
/// either the item or the attribute does not yet exist, avoiding a second
/// round-trip and eliminating race conditions.
pub async fn increment_item(
    table_name: &str,
    key: &str,
    user_id: &str,
    item_name: &str,
) -> Result<(), BotError> {
    let client = client().await;

    client
        .update_item()
        .table_name(table_name)
        .key(key, string_attr(user_id))
        .update_expression(INCREMENT_UPDATE_EXPRESSION)
        .expression_attribute_names("#item", item_name)
        .expression_attribute_values(":value", number_attr(1))
        .send()
        .await?;

    Ok(())
}

/// Scans all items in `table_name` (handling DynamoDB pagination) and extracts
/// `(key_attr, score_attr)` pairs as [`LeaderboardEntry`] records.
pub async fn scan_leaderboard(
    table_name: &str,
    key_attr: &str,
    score_attr: &str,
) -> Result<Vec<LeaderboardEntry>, BotError> {
    let client = client().await;
    let mut entries = Vec::new();
    let mut exclusive_start_key: Option<HashMap<String, AttributeValue>> = None;

    loop {
        let mut req = client.scan().table_name(table_name);
        if let Some(start_key) = exclusive_start_key {
            req = req.set_exclusive_start_key(Some(start_key));
        }

        let output = req.send().await?;
        for item in output.items() {
            if let Some(entry) = extract_leaderboard_entry(item, key_attr, score_attr) {
                entries.push(entry);
            }
        }

        match output.last_evaluated_key() {
            Some(next_key) if !next_key.is_empty() => {
                exclusive_start_key = Some(next_key.clone());
            }
            _ => break,
        }
    }

    Ok(entries)
}

/// Extracts a [`LeaderboardEntry`] from a raw DynamoDB item map.
pub fn extract_leaderboard_entry(
    item: &HashMap<String, AttributeValue>,
    key_attr: &str,
    score_attr: &str,
) -> Option<LeaderboardEntry> {
    let user_id = item.get(key_attr)?.as_s().ok()?.trim().to_string();
    if user_id.is_empty() {
        return None;
    }
    let score_str = item.get(score_attr)?.as_n().ok()?;
    let score = score_str.parse::<u64>().ok()?;
    Some(LeaderboardEntry { user_id, score })
}

/// Sorts leaderboard entries by descending score (with `user_id` tie-breaker)
/// and returns at most `limit` top entries.
pub fn top_entries(mut entries: Vec<LeaderboardEntry>, limit: usize) -> Vec<LeaderboardEntry> {
    entries.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.user_id.cmp(&b.user_id))
    });
    entries.truncate(limit);
    entries
}

/// Formats a resolved `(display_name, score)` leaderboard into a Slack message.
pub fn format_leaderboard(title: &str, unit_label: &str, entries: &[(String, u64)]) -> String {
    if entries.is_empty() {
        return format!("{title}\nNo entries recorded yet!");
    }

    let mut lines = Vec::with_capacity(entries.len() + 1);
    lines.push(title.to_string());
    for (idx, (name, score)) in entries.iter().enumerate() {
        lines.push(format!("{}. {} — {} {}", idx + 1, name, score, unit_label));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_string_and_number_attribute_values() {
        assert_eq!(string_attr("U12345"), AttributeValue::S("U12345".into()));
        assert_eq!(number_attr(1), AttributeValue::N("1".into()));
        assert_eq!(INCREMENT_UPDATE_EXPRESSION, "ADD #item :value");
    }

    fn make_item(user_id: &str, attr: &str, val: &str) -> HashMap<String, AttributeValue> {
        HashMap::from([
            (
                "user_id".to_string(),
                AttributeValue::S(user_id.to_string()),
            ),
            (attr.to_string(), AttributeValue::N(val.to_string())),
        ])
    }

    #[test]
    fn extracts_valid_leaderboard_entry() {
        let item = make_item("W123", "buns", "42");
        assert_eq!(
            extract_leaderboard_entry(&item, "user_id", "buns"),
            Some(LeaderboardEntry {
                user_id: "W123".to_string(),
                score: 42
            })
        );
    }

    #[test]
    fn skips_invalid_or_missing_leaderboard_attributes() {
        let missing_score =
            HashMap::from([("user_id".to_string(), AttributeValue::S("W123".to_string()))]);
        assert_eq!(
            extract_leaderboard_entry(&missing_score, "user_id", "buns"),
            None
        );

        let bad_number = make_item("W123", "buns", "not-a-number");
        assert_eq!(
            extract_leaderboard_entry(&bad_number, "user_id", "buns"),
            None
        );
    }

    #[test]
    fn top_entries_sorts_descending_and_limits_to_five() {
        let raw = vec![
            LeaderboardEntry {
                user_id: "U1".into(),
                score: 10,
            },
            LeaderboardEntry {
                user_id: "U2".into(),
                score: 50,
            },
            LeaderboardEntry {
                user_id: "U3".into(),
                score: 30,
            },
            LeaderboardEntry {
                user_id: "U4".into(),
                score: 50,
            },
            LeaderboardEntry {
                user_id: "U5".into(),
                score: 5,
            },
            LeaderboardEntry {
                user_id: "U6".into(),
                score: 20,
            },
            LeaderboardEntry {
                user_id: "U7".into(),
                score: 1,
            },
        ];
        let top = top_entries(raw, 5);
        assert_eq!(top.len(), 5);
        assert_eq!(
            top[0],
            LeaderboardEntry {
                user_id: "U2".into(),
                score: 50
            }
        );
        assert_eq!(
            top[1],
            LeaderboardEntry {
                user_id: "U4".into(),
                score: 50
            }
        );
        assert_eq!(
            top[2],
            LeaderboardEntry {
                user_id: "U3".into(),
                score: 30
            }
        );
        assert_eq!(
            top[3],
            LeaderboardEntry {
                user_id: "U6".into(),
                score: 20
            }
        );
        assert_eq!(
            top[4],
            LeaderboardEntry {
                user_id: "U1".into(),
                score: 10
            }
        );
    }

    #[test]
    fn formats_empty_and_populated_leaderboards() {
        let empty = format_leaderboard(":buns: *Buns Leaderboard*", "buns", &[]);
        assert!(empty.contains("No entries recorded yet!"));

        let populated = format_leaderboard(
            ":buns: *Top 5 Buns Leaderboard*",
            "buns",
            &[("Alice".into(), 12), ("Bob".into(), 7)],
        );
        assert_eq!(
            populated,
            ":buns: *Top 5 Buns Leaderboard*\n1. Alice — 12 buns\n2. Bob — 7 buns"
        );
    }
}
