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
        .key(key, AttributeValue::S(user_id.to_string()))
        .update_expression("ADD #item :value")
        .expression_attribute_names("#item", item_name)
        .expression_attribute_values(":value", AttributeValue::N("1".to_string()))
        .send()
        .await?;

    Ok(())
}
