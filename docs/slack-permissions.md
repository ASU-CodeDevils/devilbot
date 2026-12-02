# DevilBot Slack Auth Permissions Matrix

This document tracks every Slack **Events API subscription**, **Web API method**, and **Slash Command** used by DevilBot along with the exact **OAuth Bot Token (`xoxb-`)** and **User Token (`xoxp-`)** scopes required in the Slack App configuration.

A spreadsheet-importable CSV version is also maintained in [`docs/slack-permissions.csv`](./slack-permissions.csv) (compatible with Google Sheets and Microsoft Excel).

## Summary of Required OAuth Scopes

### Bot Token Scopes (`SLACK_API_BOT_TOKEN`)
| Scope | Purpose in DevilBot |
| --- | --- |
| `channels:history` | Receive public channel `message` events and read `#intros` thread replies via `conversations.replies`. |
| `channels:read` | Identify public channel join events (`member_joined_channel`) and channel metadata. |
| `chat:write` | Send messages, Block Kit onboarding DMs, threaded replies, ephemeral messages, and scheduled announcements (`chat.postMessage`, `chat.postEphemeral`, `chat.scheduleMessage`). |
| `commands` | Register and respond to Slash Commands (`/buns`, `/bounty`, `/help`). |
| `groups:history` | Receive private channel `message` events (e.g., private dev/test channels) and read thread replies. |
| `groups:read` | Identify private channel join events (`member_joined_channel`). |
| `im:history` | Receive direct message events if enabled. |
| `im:write` | Open DM conversations with new members (`conversations.open`). |
| `reactions:read` | Receive `reaction_added` events in channels the bot belongs to. |
| `reactions:write` | Add emoji reactions (`reactions.add`) for `buns`, `#intros`, and mirrored reactions. |
| `users:read` | Receive `team_join` events and resolve user IDs to canonical display names (`users.info`). |

### User Token Scopes (`SLACK_API_USER_TOKEN`)
Used only for sending the personal welcome DM from the CodeDevils officer account during `team_join` onboarding:

| Scope | Purpose in DevilBot |
| --- | --- |
| `chat:write` | Post the personal onboarding DM on behalf of the officer account (`chat.postMessage`). |
| `im:write` | Open the DM conversation between the officer account and the new member (`conversations.open`). |
| `identity.basic` *(optional)* | Required only if calling `users.identity` (Sign in with Slack). For looking up arbitrary member names by ID, prefer `users:read` + `users.info` on the bot token. |

---

## Detailed Feature-to-Permission Mapping

### Event Subscriptions (Bot Events)
| Slack Event | Token Type | Required OAuth Scopes | Handler / Module | Feature Description |
| --- | --- | --- | --- | --- |
| `message.channels` | Bot | `channels:history` | `event_handlers/message_event_handler.rs` | Listens for `ping`, `buns`, and `#intros` welcome thread replies in public channels. |
| `message.groups` | Bot | `groups:history` | `event_handlers/message_event_handler.rs` | Listens for messages in private channels (such as `#devil-bot-test`). |
| `reaction_added` | Bot | `reactions:read` | `event_handlers/reaction_added_event_handler.rs` | Mirrors curated emoji reactions in channels DevilBot has joined. |
| `team_join` | Bot | `users:read` | `event_handlers/team_join_event_handler.rs` | Triggers automated onboarding DMs when a new member joins the workspace. |
| `member_joined_channel` | Bot | `channels:read`, `groups:read` | Planned (`#62`) | Sends onboarding guidance when someone joins the DevilBot dev channel. |

### Slack Web API Methods
| API Method | Token Type | Required OAuth Scopes | Wrapper / Module | Feature Description |
| --- | --- | --- | --- | --- |
| `chat.postMessage` | Bot & User | `chat:write` | `slack/chat.rs` (`post_message`, `reply_message`, `post_message_with_content`) | Posts `pong`, Block Kit onboarding DMs, personal officer welcome DMs, and `#intros` thread replies. |
| `chat.postEphemeral` | Bot | `chat:write` | `slack/chat.rs` (`post_ephemeral_message`) | Posts private in-channel responses visible only to the invoking user (e.g., `/help`). |
| `chat.scheduleMessage` | Bot (or User) | `chat:write` | Planned (`#37`) | Schedules future channel announcements at a given Unix timestamp. |
| `conversations.open` | Bot & User | `im:write` (and `mpim:write` for group DMs) | `slack/conversations.rs` (`open`) | Opens a DM channel between DevilBot (or officer account) and a new member. |
| `conversations.replies` | Bot | `channels:history`, `groups:history`, `im:history`, `mpim:history` | `slack/conversations.rs` (`get_replies`) | Checks whether DevilBot has already replied to a thread in `#intros`. |
| `reactions.add` | Bot | `reactions:write` | `slack/reactions.rs` (`add`) | Adds `:buns:`, `#intros` welcome emojis, and mirrored reaction emojis. |
| `users.info` | Bot | `users:read` | Planned (`#30`, `#28`, `#57`) | Maps Slack user / enterprise user IDs (`U...`/`W...`) to canonical display names for leaderboards. |
| `users.identity` | User | `identity.basic` | Planned (`#30`) | Retrieves the authenticated user's own identity (Sign in with Slack flow). |

### Slash Commands
| Slash Command | Token Type | Required OAuth Scopes | Status / Issue | Description |
| --- | --- | --- | --- | --- |
| `/buns` | Bot | `commands`, `users:read` | Planned (`#28`) | Displays the top 5 users on the buns leaderboard with canonical names. |
| `/bounty` | Bot | `commands`, `users:read` | Planned (`#57`) | Displays the top 5 users on the bounty point leaderboard. |
| `/help` | Bot | `commands`, `chat:write` | Planned (`#49`) | Returns workspace info and a list of available DevilBot commands. |

## Updating This Matrix
Whenever a pull request adds a new Slack event subscription, Web API method, or Slash Command:
1. Update both [`docs/slack-permissions.md`](./slack-permissions.md) and [`docs/slack-permissions.csv`](./slack-permissions.csv).
2. Notify a project manager so the corresponding OAuth scopes or event subscriptions can be enabled and reinstalled on the production Slack app.
