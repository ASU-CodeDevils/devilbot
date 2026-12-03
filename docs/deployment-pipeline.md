# DevilBot Continuous Deployment Pipeline

This guide covers how DevilBot automatically deploys production updates from merged commits on `main` while preventing developers from deploying directly to the production CDK stack.

## Architecture
- **OIDC Authentication (`lib/devil-bot-pipeline.ts`)**: `DevilBotGitHubActionRoleStack` uses [`cdk-pipelines-github`](https://github.com/cdklabs/cdk-pipelines-github)'s `GitHubActionRole` construct to establish an AWS IAM OpenID Connect role (`DevilBotGitHubDeployRole`) scoped strictly to:
  - `repo:ASU-CodeDevils/devilbot:ref:refs/heads/main`
  - `repo:ASU-CodeDevils/devilbot:environment:production`
- **GitHub Actions Workflow (`.github/workflows/deploy.yaml`)**: Runs on pushes to `main` (or manual `workflow_dispatch`), compiles the Rust `x86_64-unknown-linux-musl` Lambda binary, runs Rust & CDK unit tests, assumes the OIDC role, and deploys `DevilBotRustCdkStack`.
- **Developer Guardrails (`DevilBotDenyDirectProdDeploy`)**: `DevilBotGitHubActionRoleStack` also provisions a reusable IAM Managed Policy (`DevilBotDenyDirectProdDeploy`) that explicitly denies direct CloudFormation mutations against `DevilBotRustCdkStack` while leaving `DevilBotRustCdkStackDev` open for developer testing.

## One-Time AWS Admin Setup

1. **Deploy the OIDC Role & Guardrail Policy stack** (run once with an AWS admin account):
   ```bash
   npx cdk deploy \
     --app "npx ts-node --prefer-ts-exts bin/devil-bot-pipeline.ts" \
     DevilBotGitHubActionRoleStack
   ```
   > If your AWS account already has the GitHub OIDC provider (`https://token.actions.githubusercontent.com`), pass `-c useExistingOidcProvider=true`.
2. Copy the `GitHubDeployRoleArn` CloudFormation output value.
3. **Restrict direct developer deploys to production**:
   - In the AWS IAM Console, attach the `DevilBotDenyDirectProdDeploy` managed policy to your developer IAM group(s) or developer IAM users.
   - Developers can continue deploying `DevilBotRustCdkStackDev` in their own accounts/stages, while only the `main` CD pipeline can mutate `DevilBotRustCdkStack`.

## GitHub Repository Configuration

1. In GitHub, open **Settings -> Environments** and create an environment named **`production`**.
   - Recommended: restrict deployment branches to `main` (and optionally add required reviewers for manual promotion gates).
2. Add the following **Environment Secrets** under `production`:
   - `AWS_DEPLOY_ROLE_ARN`: The `GitHubDeployRoleArn` output from step 2 above.
   - `SLACK_API_BOT_TOKEN`: Production Slack Bot User OAuth token (`xoxb-...`).
   - `SLACK_API_USER_TOKEN`: Production Slack User OAuth token (`xoxp-...`).
   - `DISCORD_BOT_TOKEN` *(optional)*: Discord Bot Token used for outbound Discord REST API v10 requests.
3. Add the following **Repository / Environment Variables**:
   - `ENABLE_PROD_DEPLOY`: Set to `true` once AWS OIDC and secrets are configured to enable automatic deployments on every merge to `main`.
   - `AWS_REGION` *(optional)*: Defaults to `us-east-1`.
   - `DEVILBOT_DEV_CHANNEL_ID` *(optional)*: Slack channel ID for the DevilBot Dev channel onboarding welcome (`member_joined_channel`).
   - `DISCORD_PUBLIC_KEY` *(optional)*: Hex-encoded Ed25519 public key from the Discord Developer Portal for verifying Interaction signatures.

## Re-synthesizing with `cdk-pipelines-github`
If you want to generate a multi-stage CDK Pipelines workflow file directly from `createDevilBotPipeline`, run:
```bash
AWS_DEPLOY_ROLE_ARN="arn:aws:iam::<ACCOUNT_ID>:role/DevilBotGitHubDeployRole" \
  npx cdk synth --app "npx ts-node --prefer-ts-exts bin/devil-bot-pipeline.ts"
```
