use crate::{slack, BotError};

/// Builds the CodeDevils workspace and DevilBot help guide shown in response to `/help`.
///
/// Accepts an optional `topic` (`"channels"`, `"commands"`, or `"contributing"`)
/// to narrow the guide, or returns the full overview when empty/unrecognized.
pub fn build_help_message(topic: Option<&str>) -> String {
    match topic
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("channels") => CHANNELS_HELP.to_string(),
        Some("commands") => COMMANDS_HELP.to_string(),
        Some("contributing") => CONTRIBUTING_HELP.to_string(),
        _ => format!(
            "{OVERVIEW_HEADER}\n\n{CHANNELS_HELP}\n\n{COMMANDS_HELP}\n\n{CONTRIBUTING_HELP}"
        ),
    }
}

/// Posts the help guide as an ephemeral message visible only to `user` in `channel`.
pub async fn send_ephemeral(
    channel: &str,
    user: &str,
    topic: Option<&str>,
) -> Result<(), BotError> {
    let message = build_help_message(topic);
    slack::chat::post_ephemeral_message(channel, user, &message).await
}

const OVERVIEW_HEADER: &str = ":partywizard: *CodeDevils Workspace & DevilBot Help*\n\
Welcome to ASU CodeDevils! Here's a quick guide to our Slack workspace and DevilBot.";

const CHANNELS_HELP: &str = "*Key Channels & Links*\n\
• <#C30L07P18> — Official announcements and bi-weekly Wednesday 6:30 PM MST Zoom meeting links\n\
• <#CMGU8033K> — Introduce yourself to the community\n\
• <#C2N5P84BD> — General chat and hanging out with fellow CodeDevils\n\
• `#about` — Current CodeDevils officer directory\n\
• Discord Server: https://discord.gg/xG4VnS2hfZ\n\
• GitHub Organization: https://github.com/ASU-CodeDevils";

const COMMANDS_HELP: &str = "*DevilBot Commands*\n\
• `/help [channels|commands|contributing]` — Show this workspace & bot guide (only visible to you)\n\
• `/buns` — View the top 5 users on the buns leaderboard\n\
• `/bounty` — View the top 5 users on the bounty points leaderboard\n\
• `ping` — Check if DevilBot is online (`pong`)";

const CONTRIBUTING_HELP: &str = "*Want to Contribute to DevilBot?*\n\
DevilBot is an open-source CodeDevils project written in Rust + AWS CDK:\n\
• Repo: https://github.com/ASU-CodeDevils/devilbot\n\
• Check `CONTRIBUTING.md` and look for `good first issue` tickets to get started!";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_help_includes_channels_commands_and_contributing() {
        let msg = build_help_message(None);
        assert!(msg.contains("Key Channels & Links"));
        assert!(msg.contains("<#C30L07P18>"));
        assert!(msg.contains("<#CMGU8033K>"));
        assert!(msg.contains("/buns"));
        assert!(msg.contains("/bounty"));
        assert!(msg.contains("/help"));
        assert!(msg.contains("https://github.com/ASU-CodeDevils/devilbot"));
    }

    #[test]
    fn supports_focused_help_topics() {
        let channels = build_help_message(Some("  CHANNELS "));
        assert!(channels.contains("Key Channels & Links"));
        assert!(!channels.contains("DevilBot Commands"));

        let commands = build_help_message(Some("commands"));
        assert!(commands.contains("/buns"));
        assert!(!commands.contains("Key Channels & Links"));

        let contributing = build_help_message(Some("contributing"));
        assert!(contributing.contains("CONTRIBUTING.md"));
        assert!(!commands.contains("CONTRIBUTING.md"));
    }
}
