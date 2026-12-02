#!/usr/bin/env node
import 'source-map-support/register'
import * as cdk from 'aws-cdk-lib'
import {
  createDevilBotPipeline,
  DevilBotGitHubActionRoleStack,
} from '../lib/devil-bot-pipeline'

const app = new cdk.App()
const region = app.node.tryGetContext('region') || 'us-east-1'
const useExistingOidcProvider =
  app.node.tryGetContext('useExistingOidcProvider') === 'true'

// One-time stack deployed by an AWS admin to set up GitHub OIDC trust and developer guardrails.
new DevilBotGitHubActionRoleStack(app, 'DevilBotGitHubActionRoleStack', {
  env: { region },
  useExistingOidcProvider,
})

// Synthesize the cdk-pipelines-github deployment workflow when an OIDC role ARN is provided.
const roleArn =
  app.node.tryGetContext('gitHubActionRoleArn') ||
  process.env.AWS_DEPLOY_ROLE_ARN
if (roleArn) {
  createDevilBotPipeline(app, 'DevilBotPipeline', {
    gitHubActionRoleArn: roleArn,
    region,
  })
}
