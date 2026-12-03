# DevilBot

[![Check and Lint](https://github.com/ASU-CodeDevils/devilbot/actions/workflows/check-and-lint.yaml/badge.svg)](https://github.com/ASU-CodeDevils/devilbot/actions/workflows/check-and-lint.yaml)
[![Test with Code Coverage](https://github.com/ASU-CodeDevils/devilbot/actions/workflows/build-and-test.yaml/badge.svg)](https://github.com/ASU-CodeDevils/devilbot/actions/workflows/build-and-test.yaml)
[![codecov](https://codecov.io/gh/ASU-CodeDevils/devilbot/branch/main/graph/badge.svg?token=6NS5GOSXZ2)](https://codecov.io/gh/ASU-CodeDevils/devilbot)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)

## Table of Contents
1. [Overview](#overview)
2. [Architecture & Project Structure](#architecture--project-structure)
3. [Prerequisites](#prerequisites)
4. [Getting Started with Git](#getting-started-with-git)
5. [Setting Up Your AWS Account](#setting-up-your-aws-account)
6. [Connecting Your AWS Account Locally](#connecting-your-aws-account-locally)
7. [Building and Deploying](#building-and-deploying)
8. [Environment Variables](#environment-variables)
9. [Testing Against a Personal Slack Bot](#testing-against-a-personal-slack-bot)
10. [Useful Commands](#useful-commands)
11. [Testing with HTTP POST Requests](#testing-with-http-post-requests)
12. [How to Enable API Throttling](#how-to-enable-api-throttling)
13. [References](#references)

## Overview
- A serverless Rust bot built for ASU CodeDevils' Slack and Discord communities.
- All cloud infrastructure is defined as code using **AWS CDK v2** (TypeScript), with an OIDC-backed GitHub Actions CD pipeline.
- **AWS API Gateway** exposes a static HTTPS endpoint backed by a custom-runtime (`provided.al2023`) **AWS Lambda** function written in Rust and backed by **Amazon DynamoDB** (`buns-table` and `bounty-table`).

## Architecture & Project Structure
```text
.
├── bin/
│   ├── devil-bot-rust-cdk.ts       # CDK app entrypoint (prod & dev stages)
│   └── devil-bot-pipeline.ts       # OIDC deploy role & cdk-pipelines-github entrypoint
├── lib/
│   ├── devil-bot-rust-cdk-stack.ts # Lambda, API Gateway, DynamoDB tables, LogGroup stack
│   └── devil-bot-pipeline.ts       # GitHub OIDC role, prod-deploy guardrail & CD pipeline
├── test/
│   ├── devil-bot-rust-cdk.test.ts  # Jest CDK stack assertions
│   └── devil-bot-pipeline.test.ts  # Jest CD pipeline & IAM guardrail assertions
├── docs/
│   ├── deployment-pipeline.md      # Continuous deployment & AWS OIDC setup guide
│   ├── slack-permissions.md        # Slack OAuth scopes & feature permissions matrix
│   └── slack-permissions.csv       # Spreadsheet-importable permissions matrix
├── resources/
│   ├── Cargo.toml                  # Rust crate manifest
│   └── src/
│       ├── lib.rs                  # Lambda HTTP handler (Slack Events, Slash Commands, Discord)
│       ├── main.rs                 # Lambda bootstrap binary entrypoint
│       ├── messaging.rs            # Platform-agnostic messaging layer (Slack & Discord)
│       ├── services.rs             # Injectable BotConfig, SlackApi & DynamoStore traits + mocks
│       ├── aws/                    # DynamoDB client, atomic updates & leaderboard scans
│       ├── commands/               # Commands (ping, buns, bounty, help, onboard_user, devilbot_dev_welcome, introduction_reply)
│       ├── discord/                # Discord Interactions Ed25519 verification & REST API v10 client
│       ├── event_handlers/         # Slack Events API handlers (message, member_joined_channel, reaction_added, team_join)
│       └── slack/                  # Slack Web API wrappers (chat, client, conversations, reactions, slash_commands, users)
├── codecov.yml                     # Codecov patch & project coverage gates
├── build-function.sh               # Cross-compiles the musl Lambda binary & builds CDK
└── clean.sh                        # Cleans Cargo, npm, and CDK build artifacts
```

## Prerequisites
- **Rust** (stable toolchain): https://rustup.rs/
- **Node.js v20+** (LTS recommended): https://nodejs.org/en/download/
- **AWS CLI v2**: https://docs.aws.amazon.com/cli/latest/userguide/getting-started-install.html
- **AWS CDK v2 CLI**: `npm install -g aws-cdk` (or run via `npx cdk`)

## Getting Started with Git
1. Clone the repository:
   ```bash
   git clone https://github.com/ASU-CodeDevils/devilbot.git
   cd devilbot
   ```
2. Read [`CONTRIBUTING.md`](./CONTRIBUTING.md) before opening a pull request.

## Setting Up Your AWS Account
1. Create a personal AWS account: https://aws.amazon.com
2. Open the **IAM** console (search for "IAM" in the AWS console search bar).
3. Select **Users** under **Access Management** and click **Create user**.
4. Choose a username such as `devil-bot-test-user-<your_asu_alias>` (for example, `devil-bot-test-user-jtmichel`).
5. Under permissions, select **Attach policies directly** and attach **AdministratorAccess** (or a narrower custom policy scoped to CloudFormation, Lambda, API Gateway, DynamoDB, IAM, S3, and CloudWatch Logs).
6. After creating the user, open **Security credentials** -> **Create access key** -> **Command Line Interface (CLI)**.
7. Copy your **Access key ID** and **Secret access key** temporarily for `aws configure`, then discard any local plaintext copy.

## Connecting Your AWS Account Locally
1. Run `aws configure` in your terminal:
   - **AWS Access Key ID**: your Access key ID
   - **AWS Secret Access Key**: your Secret access key
   - **Default region name**: `us-east-1`
   - **Default output format**: leave blank (press Enter)

## Building and Deploying

### First-Time Setup (macOS, Linux x86_64/aarch64, Windows WSL 2)
> On Windows, install Ubuntu via [WSL 2](https://learn.microsoft.com/en-us/windows/wsl/install) and run all steps inside WSL.

1. Ensure Rust, Node.js v20+, AWS CLI, and AWS CDK are installed and configured.
2. Make the build script executable and build the Rust Lambda binary + CDK app:
   ```bash
   chmod +x build-function.sh
   ./build-function.sh
   ```
3. Bootstrap CDK in your AWS account (one-time per account/region):
   ```bash
   npx cdk bootstrap
   ```
4. Deploy the development stack:
   ```bash
   npx cdk deploy DevilBotRustCdkStackDev
   ```

### Subsequent Deploys
```bash
./build-function.sh
npx cdk diff DevilBotRustCdkStackDev
npx cdk deploy DevilBotRustCdkStackDev
```

We define two CDK stacks so development and production can coexist cleanly:
- `DevilBotRustCdkStackDev` — sets `IS_DEVELOPMENT=true` (restricts responses to `#devil-bot-test` and skips workspace-wide onboarding DMs).
- `DevilBotRustCdkStack` — sets `IS_DEVELOPMENT=false` (production stage).

> Make sure your Slack app tokens and Request URL match the stack/stage you are deploying.

## Environment Variables
Configured on the Lambda function in [`lib/devil-bot-rust-cdk-stack.ts`](./lib/devil-bot-rust-cdk-stack.ts):

| Variable | Description |
| --- | --- |
| `RUST_BACKTRACE` | Enables Rust stack traces in CloudWatch logs (`1`). |
| `SLACK_API_BOT_TOKEN` | Slack Bot User OAuth Token (`xoxb-...`). Pass at deploy time via shell env var; never commit secrets! |
| `SLACK_API_USER_TOKEN` | Slack User OAuth Token (`xoxp-...`) used for personal onboarding DMs. Never commit secrets! |
| `DISCORD_BOT_TOKEN` | Discord Bot Token used for outbound Discord REST API v10 requests. Never commit secrets! |
| `DISCORD_PUBLIC_KEY` | Hex-encoded Ed25519 public key from the Discord Developer Portal used to verify Interaction signatures. |
| `BUNS_TABLE_NAME` | Automatically injected name of the DynamoDB `buns-table`. |
| `BOUNTY_TABLE_NAME` | Automatically injected name of the DynamoDB `bounty-table` backing `/bounty` (`user_id` string PK, `points` number attribute). |
| `IS_DEVELOPMENT` | `'true'` for dev stacks (limits bot activity to `TEST_CHANNEL_ID`); `'false'` for production. |
| `TEST_CHANNEL_ID` | Slack channel ID for safe development testing (`C0351GJ62Q0` / `#devil-bot-test`). |
| `INTROS_CHANNEL_ID` | Slack channel ID for `#intros` (`CMGU8033K`). |
| `DEVILBOT_DEV_CHANNEL_ID` | Slack channel ID for the DevilBot Dev channel where joining members receive onboarding guidance. |

## Testing Against a Personal Slack Bot
1. After deploying with `npx cdk deploy DevilBotRustCdkStackDev`, copy the API Gateway **Invoke URL** from the CDK deploy output (or from **API Gateway** -> **RustSlackEndpoint** -> **Stages** -> **prod** in `us-east-1`).
2. Share the Invoke URL with a CodeDevils officer to configure your personal Slack test app, or configure your own Slack workspace app.
3. Export your tokens in your shell before deploying (do **not** hardcode tokens into git-tracked files):
   ```bash
   export SLACK_API_BOT_TOKEN="xoxb-..."
   export SLACK_API_USER_TOKEN="xoxp-..."
   npx cdk deploy DevilBotRustCdkStackDev
   ```
   > **Warning:** Never commit Slack tokens to Git. Slack automatically revokes exposed tokens and uninstalls the app.
4. While developing, limit testing to `#devil-bot-test` (`C0351GJ62Q0`).

## Useful Commands

### Rust
- `cargo check --all-targets --manifest-path resources/Cargo.toml` — type-check the Rust code
- `cargo test --manifest-path resources/Cargo.toml` — run Rust unit tests
- `cargo fmt --all --check --manifest-path resources/Cargo.toml` — check Rust formatting
- `cargo clippy --all-targets --all-features --manifest-path resources/Cargo.toml -- -D warnings` — run Clippy lints
- `rustup update` — update your Rust toolchain

### TypeScript / CDK
- `npm run build` — compile TypeScript to JavaScript
- `npm run watch` — watch for TypeScript changes and compile
- `npm test` — run Jest CDK infrastructure tests
- `npm run prettier` / `npm run prettier:check` — format or check TypeScript formatting
- `npx cdk synth` — emit the synthesized CloudFormation template
- `npx cdk diff <StackName>` — compare deployed stack with local changes
- `npx cdk deploy DevilBotRustCdkStackDev` — deploy the dev stack
- `npx cdk deploy DevilBotRustCdkStack` — deploy the prod stack

## Testing with HTTP POST Requests
You can invoke your API Gateway endpoint directly using `curl` (or an API client like Postman/Insomnia) and inspect CloudWatch Logs without spamming Slack channels.

### Example `curl` Request (URL Verification Challenge)
```bash
curl -X POST "<YOUR_API_GATEWAY_INVOKE_URL>" \
  -H "Content-Type: application/json" \
  -d '{
    "token": "Jhj5dZrVaK7ZwHHjRyZWjbDl",
    "challenge": "3eZbrw1aBm2rZgRNFdxV2595E9CY3gmdALWMmHkvFXO7tYXAYM8P",
    "type": "url_verification"
  }'
```
Expected response: `{"challenge":"3eZbrw1aBm2rZgRNFdxV2595E9CY3gmdALWMmHkvFXO7tYXAYM8P"}`

### Example Message Event Payload JSON
```json
{
  "api_app_id": "XXXXXXXXXXX",
  "authorizations": [
    {
      "enterprise_id": "XXXXXXXXX",
      "is_bot": false,
      "is_enterprise_install": false,
      "team_id": "XXXXXXXXX",
      "user_id": "XXXXXXXXX"
    }
  ],
  "enterprise_id": "XXXXXXXXX",
  "event": {
    "channel": "C0351GJ62Q0",
    "channel_type": "group",
    "client_msg_id": "9173c749-d7b3-4330-9576-590740901793",
    "event_ts": "1645903860.916719",
    "team": "XXXXXXXXX",
    "text": "ping",
    "ts": "1645903860.916719",
    "type": "message",
    "user": "UXXXXXXXX"
  },
  "event_id": "Ev0356A5S917",
  "event_time": 1645903860,
  "is_ext_shared_channel": false,
  "team_id": "XXXXXXXXX",
  "token": "oooooooooooooooooo",
  "type": "event_callback"
}
```

## How to Enable API Throttling
1. Sign in to the AWS Console and open **API Gateway**.
2. Select **RustSlackEndpoint**.
3. Open **Usage Plans** in the left navigation bar and create a new usage plan.
4. Recommended quota: cap requests at 900,000/month to stay comfortably within the AWS Free Tier.

## References
- [Slack Auth Permissions Matrix (Markdown)](./docs/slack-permissions.md) & [Spreadsheet CSV](./docs/slack-permissions.csv)
- [Continuous Deployment Pipeline Guide](./docs/deployment-pipeline.md)
- [Slack-Morphism Documentation](https://slack-rust.abdolence.dev/)
- [Slack Events API](https://api.slack.com/apis/connections/events-api)
- [Slack URL Verification Challenge](https://api.slack.com/events/url_verification)
- [AWS CDK v2 Developer Guide](https://docs.aws.amazon.com/cdk/v2/guide/home.html)

