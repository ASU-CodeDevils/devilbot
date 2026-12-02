use crate::slack;

/// Responds with `"pong"` in `channel` when a message contains `"ping"`.
///
/// Serves as a minimal example command for contributors adding new commands.
pub async fn run(channel: &str) {
    if let Err(err) = slack::chat::post_message("pong", channel, true).await {
        log::error!("Failed to send ping response: {}", err);
    }
}
