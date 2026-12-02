use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use lambda_http::Request;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::messaging::{evaluate_message, IncomingMessage, MessagingPlatform};
use crate::BotError;

/// Environment variable storing the Discord Application hex-encoded Ed25519 public key.
pub const DISCORD_PUBLIC_KEY: &str = "DISCORD_PUBLIC_KEY";

/// Discord Interaction type constants.
pub const INTERACTION_TYPE_PING: u8 = 1;
pub const INTERACTION_TYPE_APPLICATION_COMMAND: u8 = 2;

/// Discord Interaction response type constants.
pub const RESPONSE_TYPE_PONG: u8 = 1;
pub const RESPONSE_TYPE_CHANNEL_MESSAGE_WITH_SOURCE: u8 = 4;

/// Subset of Discord Interaction JSON fields handled by the serverless Lambda endpoint.
///
/// See <https://discord.com/developers/docs/interactions/receiving-and-responding>.
#[derive(Debug, Clone, Deserialize)]
pub struct DiscordInteraction {
    #[serde(rename = "type")]
    pub kind: u8,
    pub id: Option<String>,
    pub channel_id: Option<String>,
    pub data: Option<DiscordInteractionData>,
    pub member: Option<DiscordMember>,
    pub user: Option<DiscordUser>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DiscordInteractionData {
    pub name: String,
    #[serde(default)]
    pub options: Vec<DiscordCommandOption>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DiscordCommandOption {
    pub name: String,
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DiscordMember {
    pub user: Option<DiscordUser>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DiscordUser {
    pub id: String,
    #[serde(default)]
    pub bot: bool,
}

/// Returns `true` when the HTTP request carries Discord's Ed25519 signature headers.
pub fn is_discord_request(request: &Request) -> bool {
    let headers = request.headers();
    headers.contains_key("x-signature-ed25519") && headers.contains_key("x-signature-timestamp")
}

/// Extracts `(signature_hex, timestamp)` headers from a Discord Interactions HTTP request.
pub fn extract_signature_headers(request: &Request) -> Option<(&str, &str)> {
    let headers = request.headers();
    let signature = headers.get("x-signature-ed25519")?.to_str().ok()?;
    let timestamp = headers.get("x-signature-timestamp")?.to_str().ok()?;
    Some((signature, timestamp))
}

/// Verifies a Discord Interactions Ed25519 signature over `timestamp || raw_body`.
///
/// Discord requires HTTP Interaction endpoints to verify every incoming request
/// and reject invalid signatures with `401 Unauthorized`.
pub fn verify_signature(
    public_key_hex: &str,
    timestamp: &str,
    raw_body: &[u8],
    signature_hex: &str,
) -> Result<(), BotError> {
    let key_bytes = hex::decode(public_key_hex.trim())
        .map_err(|err| format!("Invalid DISCORD_PUBLIC_KEY hex: {err}"))?;
    let key_array: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| "DISCORD_PUBLIC_KEY must be 32 bytes (64 hex chars)")?;
    let verifying_key = VerifyingKey::from_bytes(&key_array)
        .map_err(|err| format!("Invalid Ed25519 public key: {err}"))?;

    let sig_bytes = hex::decode(signature_hex.trim())
        .map_err(|err| format!("Invalid X-Signature-Ed25519 hex: {err}"))?;
    let sig_array: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "X-Signature-Ed25519 must be 64 bytes (128 hex chars)")?;
    let signature = Signature::from_bytes(&sig_array);

    let mut message = Vec::with_capacity(timestamp.len() + raw_body.len());
    message.extend_from_slice(timestamp.as_bytes());
    message.extend_from_slice(raw_body);

    verifying_key
        .verify(&message, &signature)
        .map_err(|_| "Discord Ed25519 signature verification failed".into())
}

/// Converts a Discord `APPLICATION_COMMAND` interaction into a platform-agnostic
/// [`IncomingMessage`] tagged with [`MessagingPlatform::Discord`].
pub fn interaction_to_incoming_message(
    interaction: &DiscordInteraction,
) -> Option<IncomingMessage> {
    let data = interaction.data.as_ref()?;
    let user = interaction
        .member
        .as_ref()
        .and_then(|m| m.user.as_ref())
        .or(interaction.user.as_ref());

    let mut text = data.name.clone();
    for opt in &data.options {
        if let Some(val) = opt.value.as_ref().and_then(|v| v.as_str()) {
            text.push(' ');
            text.push_str(val);
        }
    }

    Some(IncomingMessage {
        platform: MessagingPlatform::Discord,
        channel_id: interaction.channel_id.clone().unwrap_or_default(),
        user_id: user.map(|u| u.id.clone()),
        text,
        message_id: interaction.id.clone(),
        thread_id: None,
        is_bot: user.map(|u| u.bot).unwrap_or(false),
    })
}

/// Processes a verified [`DiscordInteraction`] and returns the Discord JSON response body.
pub fn handle_interaction(interaction: &DiscordInteraction) -> Value {
    match interaction.kind {
        INTERACTION_TYPE_PING => json!({ "type": RESPONSE_TYPE_PONG }),
        INTERACTION_TYPE_APPLICATION_COMMAND => {
            if let Some(msg) = interaction_to_incoming_message(interaction) {
                if let Some(reply) = evaluate_message(&msg) {
                    let content = reply.text.unwrap_or_else(|| {
                        reply
                            .reaction
                            .map(|r| format!(":{r}:"))
                            .unwrap_or_else(|| "Done!".to_string())
                    });
                    return json!({
                        "type": RESPONSE_TYPE_CHANNEL_MESSAGE_WITH_SOURCE,
                        "data": { "content": content }
                    });
                }
            }
            json!({
                "type": RESPONSE_TYPE_CHANNEL_MESSAGE_WITH_SOURCE,
                "data": { "content": "Command received by DevilBot!" }
            })
        }
        other => {
            log::info!("Unhandled Discord interaction type: {}", other);
            json!({
                "type": RESPONSE_TYPE_CHANNEL_MESSAGE_WITH_SOURCE,
                "data": { "content": "Unsupported interaction type." }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_keypair() -> (SigningKey, String) {
        let secret = [42u8; 32];
        let signing_key = SigningKey::from_bytes(&secret);
        let pub_hex = hex::encode(signing_key.verifying_key().to_bytes());
        (signing_key, pub_hex)
    }

    #[test]
    fn verifies_valid_ed25519_signature_and_rejects_tampered_payload() {
        let (signing_key, pub_hex) = test_keypair();
        let timestamp = "1700000000";
        let body = br#"{"type":1}"#;

        let mut msg = Vec::new();
        msg.extend_from_slice(timestamp.as_bytes());
        msg.extend_from_slice(body);
        let sig_hex = hex::encode(signing_key.sign(&msg).to_bytes());

        assert!(verify_signature(&pub_hex, timestamp, body, &sig_hex).is_ok());
        assert!(verify_signature(&pub_hex, timestamp, br#"{"type":2}"#, &sig_hex).is_err());
        assert!(verify_signature("not-hex", timestamp, body, &sig_hex).is_err());
        assert!(verify_signature(&pub_hex, timestamp, body, "deadbeef").is_err());
    }

    #[test]
    fn handles_discord_ping_and_application_command_via_agnostic_logic() {
        let ping: DiscordInteraction = serde_json::from_value(json!({ "type": 1 })).unwrap();
        assert_eq!(handle_interaction(&ping), json!({ "type": 1 }));

        let cmd: DiscordInteraction = serde_json::from_value(json!({
            "type": 2,
            "id": "int-123",
            "channel_id": "987654321",
            "data": { "name": "ping" },
            "member": { "user": { "id": "111222", "bot": false } }
        }))
        .unwrap();

        let incoming = interaction_to_incoming_message(&cmd).unwrap();
        assert_eq!(incoming.platform, MessagingPlatform::Discord);
        assert_eq!(incoming.channel_id, "987654321");

        let resp = handle_interaction(&cmd);
        assert_eq!(resp["type"], 4);
        assert_eq!(resp["data"]["content"], "pong");

        // Command with option triggering buns reaction fallback
        let buns_cmd: DiscordInteraction = serde_json::from_value(json!({
            "type": 2,
            "id": "int-124",
            "channel_id": "987654321",
            "data": {
                "name": "say",
                "options": [{ "name": "text", "value": "this is buns" }]
            },
            "user": { "id": "222333", "bot": false }
        }))
        .unwrap();
        let buns_resp = handle_interaction(&buns_cmd);
        assert_eq!(buns_resp["type"], 4);
        assert_eq!(buns_resp["data"]["content"], ":buns:");

        // Command with no matching reply falls back cleanly
        let other_cmd: DiscordInteraction = serde_json::from_value(json!({
            "type": 2,
            "data": { "name": "status" }
        }))
        .unwrap();
        let other_resp = handle_interaction(&other_cmd);
        assert_eq!(
            other_resp["data"]["content"],
            "Command received by DevilBot!"
        );

        // Unsupported interaction type
        let unknown: DiscordInteraction = serde_json::from_value(json!({ "type": 99 })).unwrap();
        let unknown_resp = handle_interaction(&unknown);
        assert_eq!(
            unknown_resp["data"]["content"],
            "Unsupported interaction type."
        );
    }
}
