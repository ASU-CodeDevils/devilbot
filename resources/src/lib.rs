use std::env;

use lambda_http::http::StatusCode;
use lambda_http::{Body, Error, Request, Response};
use serde_json::{json, Value};

pub mod aws;
pub mod commands;
pub mod event_handlers;
pub mod slack;

/// Type alias for boxed thread-safe errors used across the crate.
pub type BotError = Box<dyn std::error::Error + Send + Sync>;

use crate::slack::slash_commands::{
    is_slash_command_request, parse_slash_command, SlashCommandPayload, SlashCommandResponse,
};

/// Main AWS Lambda HTTP handler backing the API Gateway endpoint.
///
/// Handles:
/// - Slack retry headers (`X-Slack-Retry-Num`) by returning `200 OK` immediately
///   to avoid duplicate event processing during cold starts.
/// - Slack Slash Commands (`application/x-www-form-urlencoded`, e.g. `/buns`).
/// - Slack `url_verification` challenges by echoing the `challenge` value.
/// - Slack Events API callbacks (`team_join`, `message`, `reaction_added`).
pub async fn handler(request: Request) -> Result<Response<Body>, Error> {
    if is_slack_retry(&request) {
        log::info!("Ignoring Slack retry request");
        return ok_json(json!({ "ok": true }));
    }

    if is_slash_command_request(&request) {
        let (_parts, body) = request.into_parts();
        let slash_cmd = match parse_slash_command(&body) {
            Ok(cmd) => cmd,
            Err(err) => {
                log::warn!("Failed to parse Slack slash command payload: {}", err);
                return json_response(
                    StatusCode::BAD_REQUEST,
                    json!({ "error": "Invalid slash command payload" }),
                );
            }
        };
        let response = handle_slash_command(&slash_cmd).await;
        return ok_json(serde_json::to_value(response)?);
    }

    let (_parts, body) = request.into_parts();
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(err) => {
            log::warn!("Failed to parse request body as JSON: {}", err);
            return json_response(
                StatusCode::BAD_REQUEST,
                json!({ "error": "Invalid JSON payload" }),
            );
        }
    };

    log::debug!(
        "Received Slack payload of type: {:?}",
        payload["type"].as_str()
    );

    if let Some(challenge) = intercept_challenge_request(&payload) {
        return ok_json(json!({ "challenge": challenge }));
    }

    intercept_command(&payload).await;

    ok_json(json!({ "ok": true }))
}

/// Dispatches an incoming Slack Slash Command and returns a Slack response payload.
pub async fn handle_slash_command(cmd: &SlashCommandPayload) -> SlashCommandResponse {
    let command_name = cmd.command.trim().to_ascii_lowercase();
    match command_name.as_str() {
        "/buns" => match commands::buns::leaderboard().await {
            Ok(message) => SlashCommandResponse::in_channel(message),
            Err(err) => {
                log::error!("Failed to build /buns leaderboard: {}", err);
                SlashCommandResponse::ephemeral(
                    "Sorry, I couldn't load the buns leaderboard right now. Please try again later.",
                )
            }
        },
        "/bounty" => match commands::bounty::leaderboard().await {
            Ok(message) => SlashCommandResponse::in_channel(message),
            Err(err) => {
                log::error!("Failed to build /bounty leaderboard: {}", err);
                SlashCommandResponse::ephemeral(
                    "Sorry, I couldn't load the bounty leaderboard right now. Please try again later.",
                )
            }
        },
        "/help" => {
            let topic = (!cmd.text.trim().is_empty()).then_some(cmd.text.as_str());
            SlashCommandResponse::ephemeral(commands::help::build_help_message(topic))
        }
        _ => SlashCommandResponse::ephemeral(format!("Unknown slash command: `{}`", cmd.command)),
    }
}

/// Returns `true` if Slack sent an `X-Slack-Retry-Num` header indicating a retry.
pub fn is_slack_retry(request: &Request) -> bool {
    request.headers().contains_key("x-slack-retry-num")
}

/// Checks whether the incoming Slack payload is a `url_verification` challenge.
///
/// When creating a Slack event subscription, the endpoint must echo back the
/// `challenge` string to prove ownership.
/// See <https://api.slack.com/apis/connections/events-api>.
pub fn intercept_challenge_request(body: &Value) -> Option<String> {
    let message_type = body["type"].as_str()?;
    if message_type != "url_verification" {
        return None;
    }

    let challenge = body["challenge"].as_str()?;
    log::info!("Responding to Slack url_verification challenge");
    Some(challenge.to_string())
}

/// Dispatches an incoming Slack Events API payload to the appropriate handler.
pub async fn intercept_command(body: &Value) {
    if is_bot_event(body) {
        log::debug!("Ignoring bot event");
        return;
    }

    let Some(event_type) = body["event"]["type"].as_str() else {
        log::info!("No event type found in payload");
        return;
    };

    match event_type {
        "team_join" => event_handlers::team_join_event_handler::handle_team_join_event(body).await,
        "message" => event_handlers::message_event_handler::handle_message_event(body).await,
        "reaction_added" => {
            event_handlers::reaction_added_event_handler::handle_reaction_added_event(body).await
        }
        other => log::info!("Unhandled Slack event type: {}", other),
    }
}

/// Returns `true` if the Slack event originated from a bot message.
pub fn is_bot_event(body: &Value) -> bool {
    let event = &body["event"];
    event["subtype"].as_str() == Some("bot_message") || event["bot_id"].is_string()
}

/// Reads a required environment variable set in `lib/devil-bot-rust-cdk-stack.ts`.
///
/// Returns an error if the variable is missing or empty instead of terminating
/// the Lambda process.
pub fn get_env_var(env_var: &str) -> Result<String, BotError> {
    match env::var(env_var) {
        Ok(val) if !val.is_empty() => Ok(val),
        Ok(_) => Err(format!("Environment variable {env_var} is set but empty").into()),
        Err(err) => Err(format!("Missing required environment variable {env_var}: {err}").into()),
    }
}

/// Returns `true` when `IS_DEVELOPMENT` is set to `"true"` (case-insensitive).
///
/// Defaults to `true` when unset or unparseable so local/misconfigured
/// environments do not accidentally post to production channels.
pub fn is_development() -> bool {
    parse_bool_flag(env::var("IS_DEVELOPMENT").ok().as_deref(), true)
}

/// Parses a string boolean flag with a safe fallback default.
pub fn parse_bool_flag(value: Option<&str>, default: bool) -> bool {
    match value.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("true") | Some("1") | Some("yes") => true,
        Some("false") | Some("0") | Some("no") => false,
        _ => default,
    }
}

/// Checks whether an event in `channel` should be processed given the dev mode flag.
pub fn should_process_channel(channel: &str, is_dev: bool, test_channel_id: &str) -> bool {
    !is_dev || channel == test_channel_id
}

/// Builds a JSON HTTP response with `200 OK`.
pub fn ok_json(value: Value) -> Result<Response<Body>, Error> {
    json_response(StatusCode::OK, value)
}

/// Builds a JSON HTTP response with the specified status code.
pub fn json_response(status: StatusCode, value: Value) -> Result<Response<Body>, Error> {
    let body = serde_json::to_string(&value)?;
    let response = Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .map_err(Box::new)?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn challenge_request_returns_challenge_string() {
        let payload = json!({
            "token": "test-token",
            "challenge": "3eZbrw1aBm2rZgRNFdxV2595E9CY3gmdALWMmHkvFXO7tYXAYM8P",
            "type": "url_verification"
        });
        assert_eq!(
            intercept_challenge_request(&payload).as_deref(),
            Some("3eZbrw1aBm2rZgRNFdxV2595E9CY3gmdALWMmHkvFXO7tYXAYM8P")
        );
    }

    #[test]
    fn non_challenge_event_returns_none() {
        let payload = json!({
            "type": "event_callback",
            "event": { "type": "message", "text": "hello" }
        });
        assert_eq!(intercept_challenge_request(&payload), None);
    }

    #[test]
    fn detects_bot_events_by_subtype_or_bot_id() {
        let subtype_bot = json!({ "event": { "subtype": "bot_message" } });
        let bot_id_event = json!({ "event": { "bot_id": "B12345" } });
        let human_event = json!({ "event": { "type": "message", "user": "U12345" } });

        assert!(is_bot_event(&subtype_bot));
        assert!(is_bot_event(&bot_id_event));
        assert!(!is_bot_event(&human_event));
    }

    #[test]
    fn parse_bool_flag_handles_common_values_and_defaults() {
        assert!(parse_bool_flag(Some("true"), false));
        assert!(parse_bool_flag(Some(" TRUE "), false));
        assert!(parse_bool_flag(Some("1"), false));
        assert!(!parse_bool_flag(Some("false"), true));
        assert!(!parse_bool_flag(Some("0"), true));
        assert!(parse_bool_flag(Some("garbage"), true));
        assert!(!parse_bool_flag(None, false));
    }

    #[test]
    fn should_process_channel_enforces_dev_restriction() {
        assert!(should_process_channel("C_ANY", false, "C_TEST"));
        assert!(should_process_channel("C_TEST", true, "C_TEST"));
        assert!(!should_process_channel("C_PROD", true, "C_TEST"));
    }

    #[tokio::test]
    async fn handler_echoes_url_verification_challenge() {
        let body = serde_json::to_vec(&json!({
            "type": "url_verification",
            "challenge": "abc123"
        }))
        .unwrap();
        let req = Request::new(Body::from(body));
        let resp = handler(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let resp_json: Value = serde_json::from_slice(resp.body().as_ref()).unwrap();
        assert_eq!(resp_json, json!({ "challenge": "abc123" }));
    }

    #[tokio::test]
    async fn handler_rejects_invalid_json_with_bad_request() {
        let req = Request::new(Body::from("not json"));
        let resp = handler(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn handler_short_circuits_slack_retries() {
        let mut req = Request::new(Body::from("not even parsed"));
        req.headers_mut()
            .insert("x-slack-retry-num", "1".parse().unwrap());
        let resp = handler(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn handler_dispatches_unknown_slash_command_with_ephemeral_reply() {
        let mut req = Request::new(Body::from(
            "command=%2Funknown&user_id=U123&channel_id=C123",
        ));
        req.headers_mut().insert(
            "content-type",
            "application/x-www-form-urlencoded".parse().unwrap(),
        );
        let resp = handler(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let resp_json: Value = serde_json::from_slice(resp.body().as_ref()).unwrap();
        assert_eq!(resp_json["response_type"], "ephemeral");
        assert!(resp_json["text"].as_str().unwrap().contains("/unknown"));
    }

    #[tokio::test]
    async fn handler_rejects_malformed_slash_command_payload() {
        let mut req = Request::new(Body::from("user_id=U123"));
        req.headers_mut().insert(
            "content-type",
            "application/x-www-form-urlencoded".parse().unwrap(),
        );
        let resp = handler(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn handler_serves_help_slash_command_as_ephemeral_response() {
        let mut req = Request::new(Body::from(
            "command=%2Fhelp&text=commands&user_id=U123&channel_id=C123",
        ));
        req.headers_mut().insert(
            "content-type",
            "application/x-www-form-urlencoded".parse().unwrap(),
        );
        let resp = handler(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let resp_json: Value = serde_json::from_slice(resp.body().as_ref()).unwrap();
        assert_eq!(resp_json["response_type"], "ephemeral");
        let text = resp_json["text"].as_str().unwrap();
        assert!(text.contains("/buns"));
        assert!(text.contains("/bounty"));
    }
}
