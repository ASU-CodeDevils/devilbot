import { CfnOutput, Stack, StackProps, Stage, StageProps } from 'aws-cdk-lib'
import * as iam from 'aws-cdk-lib/aws-iam'
import { ShellStep } from 'aws-cdk-lib/pipelines'
import {
  AwsCredentials,
  GitHubActionRole,
  GitHubWorkflow,
} from 'cdk-pipelines-github'
import { Construct } from 'constructs'
import { DevilBotRustCdkStack } from './devil-bot-rust-cdk-stack'

export const DEFAULT_GITHUB_REPO = 'ASU-CodeDevils/devilbot'

export interface DevilBotStageProps extends StageProps {
  /**
   * Whether this stage deploys the development configuration.
   * Defaults to false (production).
   */
  readonly isDevelopment?: boolean
}

/**
 * CDK Stage wrapping the DevilBot application stack for use in CD pipelines.
 */
export class DevilBotStage extends Stage {
  public readonly stack: DevilBotRustCdkStack

  constructor(scope: Construct, id: string, props?: DevilBotStageProps) {
    super(scope, id, props)

    this.stack = new DevilBotRustCdkStack(this, 'DevilBotRustCdkStack', {
      isDevelopment: props?.isDevelopment ?? false,
    })
  }
}

export interface DevilBotGitHubActionRoleStackProps extends StackProps {
  /**
   * GitHub repository in `owner/repo` format allowed to assume the deploy role.
   * @default 'ASU-CodeDevils/devilbot'
   */
  readonly repository?: string

  /**
   * Set to true if the AWS account already has the GitHub OIDC provider
   * (`https://token.actions.githubusercontent.com`) registered.
   * @default false
   */
  readonly useExistingOidcProvider?: boolean

  /**
   * Name of the production CloudFormation stack to protect from direct developer deploys.
   * @default 'DevilBotRustCdkStack'
   */
  readonly prodStackName?: string
}

/**
 * One-time bootstrap stack that provisions:
 * 1. A GitHub OIDC IAM Role (`GitHubActionRole`) locked to `main` and the `production`
 *    GitHub Environment so only merged commits to `main` can deploy production.
 * 2. A reusable `DevilBotDenyDirectProdDeploy` IAM managed policy that can be attached
 *    to developer IAM users/groups to prevent direct manual deployments to production.
 */
export class DevilBotGitHubActionRoleStack extends Stack {
  public readonly deployRole: iam.IRole
  public readonly denyDirectProdDeployPolicy: iam.ManagedPolicy

  constructor(
    scope: Construct,
    id: string,
    props?: DevilBotGitHubActionRoleStackProps,
  ) {
    super(scope, id, props)

    const repository = props?.repository ?? DEFAULT_GITHUB_REPO
    const prodStackName = props?.prodStackName ?? 'DevilBotRustCdkStack'

    const provider = props?.useExistingOidcProvider
      ? GitHubActionRole.existingGitHubActionsProvider(this)
      : undefined

    const actionRole = new GitHubActionRole(this, 'DevilBotGitHubActionRole', {
      roleName: 'DevilBotGitHubDeployRole',
      provider,
      subjectClaims: [
        `repo:${repository}:ref:refs/heads/main`,
        `repo:${repository}:environment:production`,
      ],
    })
    this.deployRole = actionRole.role

    new CfnOutput(this, 'GitHubDeployRoleArn', {
      value: this.deployRole.roleArn,
      description:
        'IAM Role ARN to store as AWS_DEPLOY_ROLE_ARN in the GitHub production environment.',
    })

    // Attach this managed policy to developer IAM groups/users to block direct
    // CloudFormation mutations against the production stack while keeping dev stacks open.
    this.denyDirectProdDeployPolicy = new iam.ManagedPolicy(
      this,
      'DenyDirectProdDeployPolicy',
      {
        managedPolicyName: 'DevilBotDenyDirectProdDeploy',
        description:
          'Prevents developers from deploying or modifying the production DevilBot CDK stack directly; deployments must go through the main branch CD pipeline.',
        statements: [
          new iam.PolicyStatement({
            sid: 'DenyDirectProdCloudFormationMutations',
            effect: iam.Effect.DENY,
            actions: [
              'cloudformation:CreateStack',
              'cloudformation:UpdateStack',
              'cloudformation:DeleteStack',
              'cloudformation:CreateChangeSet',
              'cloudformation:ExecuteChangeSet',
              'cloudformation:DeleteChangeSet',
              'cloudformation:SetStackPolicy',
            ],
            resources: [
              `arn:${this.partition}:cloudformation:*:${this.account}:stack/${prodStackName}/*`,
            ],
          }),
        ],
      },
    )
  }
}

export interface DevilBotPipelineProps {
  /**
   * ARN of the OIDC IAM role provisioned by `DevilBotGitHubActionRoleStack`.
   */
  readonly gitHubActionRoleArn: string

  /**
   * Target AWS region for production deployment.
   * @default 'us-east-1'
   */
  readonly region?: string

  /**
   * Output path for the synthesized GitHub Actions workflow file.
   * @default '.github/workflows/deploy.yml'
   */
  readonly workflowPath?: string
}

/**
 * Defines a `cdk-pipelines-github` Continuous Delivery workflow that builds,
 * tests, synthesizes, and deploys DevilBot whenever commits are merged to `main`.
 */
export function createDevilBotPipeline(
  scope: Construct,
  id: string,
  props: DevilBotPipelineProps,
): GitHubWorkflow {
  const region = props.region ?? 'us-east-1'

  const pipeline = new GitHubWorkflow(scope, id, {
    workflowName: 'Deploy DevilBot (CDK Pipeline)',
    workflowPath: props.workflowPath ?? '.github/workflows/deploy.yml',
    concurrency: {
      group: 'devilbot-prod-deploy',
      cancelInProgress: false,
    },
    awsCreds: AwsCredentials.fromOpenIdConnect({
      gitHubActionRoleArn: props.gitHubActionRoleArn,
      roleSessionName: 'devilbot-cdk-pipeline',
    }),
    synth: new ShellStep('BuildAndSynth', {
      commands: [
        './build-function.sh',
        'cargo test --manifest-path resources/Cargo.toml',
        'npm ci',
        'npm run build',
        'npm test',
        'npx cdk synth --app "npx ts-node --prefer-ts-exts bin/devil-bot-pipeline.ts"',
      ],
    }),
  })

  const prodStage = new DevilBotStage(scope, 'Prod', {
    env: { region },
    isDevelopment: false,
  })
  pipeline.addStage(prodStage)

  return pipeline
}
