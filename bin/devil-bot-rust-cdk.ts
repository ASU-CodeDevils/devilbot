#!/usr/bin/env node
import 'source-map-support/register'
import * as cdk from 'aws-cdk-lib'
import { DevilBotRustCdkStack } from '../lib/devil-bot-rust-cdk-stack'

const app = new cdk.App()
const region = app.node.tryGetContext('region') || 'us-east-1'

// Production stage
new DevilBotRustCdkStack(app, 'DevilBotRustCdkStack', {
  env: { region },
  isDevelopment: false,
})

// Development stage
new DevilBotRustCdkStack(app, 'DevilBotRustCdkStackDev', {
  env: { region },
  isDevelopment: true,
})
