use aws_config::BehaviorVersion;
use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_dynamodb::Client;
use tokio::sync::OnceCell;

use crate::BotError;

static DYNAMO_CLIENT: OnceCell<Client> = OnceCell::const_new();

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_string_and_number_attribute_values() {
        assert_eq!(string_attr("U12345"), AttributeValue::S("U12345".into()));
        assert_eq!(number_attr(1), AttributeValue::N("1".into()));
        assert_eq!(INCREMENT_UPDATE_EXPRESSION, "ADD #item :value");
    }
}
