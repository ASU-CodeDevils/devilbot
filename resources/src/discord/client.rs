use std::sync::OnceLock;

use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use crate::{get_env_var, BotError};

/// Base URL for Discord REST API v10.
pub const DISCORD_API_BASE_URL: &str = "https://discord.com/api/v10";

/// Environment variable storing the Discord bot token.
pub const DISCORD_BOT_TOKEN: &str = "DISCORD_BOT_TOKEN";

static DISCORD_HTTP_CLIENT: OnceLock<Client> = OnceLock::new();

/// Returns a lazily initialized shared HTTP client for Discord REST requests.
pub fn http_client() -> Result<&'static Client, BotError> {
    if let Some(client) = DISCORD_HTTP_CLIENT.get() {
        return Ok(client);
    }
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = Client::builder()
        .user_agent("DevilBot (ASU-CodeDevils)")
        .build()?;
    Ok(DISCORD_HTTP_CLIENT.get_or_init(|| client))
}

/// Builds the Discord `Authorization` header value for a bot token.
pub fn bot_auth_header() -> Result<String, BotError> {
    let token = get_env_var(DISCORD_BOT_TOKEN)?;
    Ok(format!("Bot {}", token.trim()))
}

/// Builds the REST endpoint URL for posting messages in `channel_id`.
pub fn channel_messages_url(channel_id: &str) -> String {
    format!("{DISCORD_API_BASE_URL}/channels/{channel_id}/messages")
}

/// Builds the REST endpoint URL for adding a reaction to a message.
pub fn reaction_url(channel_id: &str, message_id: &str, emoji: &str) -> String {
    let encoded_emoji = encode_uri_component(emoji);
    format!(
        "{DISCORD_API_BASE_URL}/channels/{channel_id}/messages/{message_id}/reactions/{encoded_emoji}/@me"
    )
}

/// Builds the REST endpoint URL for opening a DM channel with a user.
pub fn create_dm_url() -> String {
    format!("{DISCORD_API_BASE_URL}/users/@me/channels")
}

/// Posts a text message to a Discord channel (`POST /channels/{channel_id}/messages`).
pub async fn send_message(channel_id: &str, content: &str) -> Result<(), BotError> {
    let client = http_client()?;
    let auth = bot_auth_header()?;

    let resp = client
        .post(channel_messages_url(channel_id))
        .header("Authorization", auth)
        .json(&json!({ "content": content }))
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(format!("Discord send_message failed with HTTP {}", resp.status()).into());
    }
    Ok(())
}

/// Posts a reply referencing `message_id` in `channel_id`.
pub async fn reply_message(
    channel_id: &str,
    message_id: &str,
    content: &str,
) -> Result<(), BotError> {
    let client = http_client()?;
    let auth = bot_auth_header()?;

    let resp = client
        .post(channel_messages_url(channel_id))
        .header("Authorization", auth)
        .json(&json!({
            "content": content,
            "message_reference": { "message_id": message_id }
        }))
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(format!("Discord reply_message failed with HTTP {}", resp.status()).into());
    }
    Ok(())
}

/// Adds an emoji reaction to a Discord message (`PUT /channels/{channel_id}/messages/{message_id}/reactions/{emoji}/@me`).
pub async fn add_reaction(channel_id: &str, message_id: &str, emoji: &str) -> Result<(), BotError> {
    let client = http_client()?;
    let auth = bot_auth_header()?;

    let resp = client
        .put(reaction_url(channel_id, message_id, emoji))
        .header("Authorization", auth)
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(format!("Discord add_reaction failed with HTTP {}", resp.status()).into());
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct DmChannelResponse {
    id: String,
}

/// Opens a direct message channel with `recipient_id` and returns its Discord channel ID.
pub async fn open_dm(recipient_id: &str) -> Result<String, BotError> {
    let client = http_client()?;
    let auth = bot_auth_header()?;

    let resp = client
        .post(create_dm_url())
        .header("Authorization", auth)
        .json(&json!({ "recipient_id": recipient_id }))
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(format!("Discord open_dm failed with HTTP {}", resp.status()).into());
    }
    let dm: DmChannelResponse = resp.json().await?;
    Ok(dm.id)
}

fn encode_uri_component(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{:02X}", byte)),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_discord_rest_urls_and_encodes_custom_emojis() {
        assert_eq!(
            channel_messages_url("123456"),
            "https://discord.com/api/v10/channels/123456/messages"
        );
        assert_eq!(
            reaction_url("123", "456", "buns:987654"),
            "https://discord.com/api/v10/channels/123/messages/456/reactions/buns%3A987654/@me"
        );
        assert_eq!(
            create_dm_url(),
            "https://discord.com/api/v10/users/@me/channels"
        );
    }

    #[test]
    fn http_client_initializes_cleanly() {
        let first = http_client().expect("creates reqwest client") as *const _;
        let second = http_client().expect("reuses reqwest client") as *const _;
        assert_eq!(first, second);
    }

    #[test]
    fn bot_auth_header_errors_when_token_unset() {
        if std::env::var(DISCORD_BOT_TOKEN).is_err() {
            assert!(bot_auth_header().is_err());
        }
    }
}
