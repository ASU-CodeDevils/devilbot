use lambda_http::Request;
use serde::{Deserialize, Serialize};

use crate::BotError;

/// Parsed payload sent by Slack when a user invokes a Slash Command.
///
/// Slack delivers slash commands as `application/x-www-form-urlencoded` HTTP POST
/// bodies. See <https://api.slack.com/interactivity/slash-commands>.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SlashCommandPayload {
    pub command: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub team_id: String,
    #[serde(default)]
    pub response_url: String,
}

/// JSON response returned directly to Slack in response to a Slash Command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlashCommandResponse {
    pub response_type: &'static str,
    pub text: String,
}

impl SlashCommandResponse {
    /// Creates an in-channel response visible to all members in the channel.
    pub fn in_channel(text: impl Into<String>) -> Self {
        Self {
            response_type: "in_channel",
            text: text.into(),
        }
    }

    /// Creates an ephemeral response visible only to the user who ran the command.
    pub fn ephemeral(text: impl Into<String>) -> Self {
        Self {
            response_type: "ephemeral",
            text: text.into(),
        }
    }
}

/// Returns `true` when the incoming HTTP request carries an
/// `application/x-www-form-urlencoded` content type (as used by Slack slash commands).
pub fn is_slash_command_request(request: &Request) -> bool {
    request
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|ct| {
            ct.to_ascii_lowercase()
                .starts_with("application/x-www-form-urlencoded")
        })
        .unwrap_or(false)
}

/// Parses an `application/x-www-form-urlencoded` Slack slash command request body.
pub fn parse_slash_command(body: &[u8]) -> Result<SlashCommandPayload, BotError> {
    let payload: SlashCommandPayload = serde_urlencoded::from_bytes(body)?;
    if payload.command.trim().is_empty() {
        return Err("Slash command payload missing 'command' field".into());
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lambda_http::Body;

    #[test]
    fn detects_form_urlencoded_content_type() {
        let mut req = Request::new(Body::Empty);
        req.headers_mut().insert(
            "content-type",
            "application/x-www-form-urlencoded; charset=utf-8"
                .parse()
                .unwrap(),
        );
        assert!(is_slash_command_request(&req));

        let mut json_req = Request::new(Body::Empty);
        json_req
            .headers_mut()
            .insert("content-type", "application/json".parse().unwrap());
        assert!(!is_slash_command_request(&json_req));
    }

    #[test]
    fn parses_valid_slash_command_body() {
        let body = b"command=%2Fbuns&text=&user_id=U12345&user_name=sparky&channel_id=C0351GJ62Q0&team_id=T123&response_url=https%3A%2F%2Fhooks.slack.com%2Fcommands%2F123";
        let payload = parse_slash_command(body).expect("valid slash command");
        assert_eq!(payload.command, "/buns");
        assert_eq!(payload.user_id, "U12345");
        assert_eq!(payload.channel_id, "C0351GJ62Q0");
        assert_eq!(payload.response_url, "https://hooks.slack.com/commands/123");
    }

    #[test]
    fn rejects_empty_command_field() {
        assert!(parse_slash_command(b"command=&user_id=U12345").is_err());
        assert!(parse_slash_command(b"user_id=U12345").is_err());
    }
}
