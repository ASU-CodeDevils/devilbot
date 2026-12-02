import * as cdk from 'aws-cdk-lib'
import { Match, Template } from 'aws-cdk-lib/assertions'
import { Code, CodeConfig } from 'aws-cdk-lib/aws-lambda'
import {
  DevilBotGitHubActionRoleStack,
  DevilBotStage,
} from '../lib/devil-bot-pipeline'

let fromAssetMock: jest.SpyInstance

beforeAll(() => {
  fromAssetMock = jest.spyOn(Code, 'fromAsset').mockReturnValue({
    isInline: false,
    bind: (): CodeConfig => ({
      s3Location: {
        bucketName: 'my-bucket',
        objectKey: 'my-key',
      },
    }),
    bindToResource: () => {
      return
    },
  } as unknown as ReturnType<typeof Code.fromAsset>)
})

afterAll(() => {
  fromAssetMock?.mockRestore()
})

describe('DevilBot CD Pipeline constructs', () => {
  test('provisions OIDC deploy role locked to main/production and deny-prod developer policy', () => {
    const app = new cdk.App()
    const stack = new DevilBotGitHubActionRoleStack(
      app,
      'TestGitHubActionRoleStack',
    )
    const template = Template.fromStack(stack)

    template.hasResourceProperties('AWS::IAM::Role', {
      RoleName: 'DevilBotGitHubDeployRole',
      AssumeRolePolicyDocument: {
        Statement: Match.arrayWith([
          Match.objectLike({
            Action: 'sts:AssumeRoleWithWebIdentity',
            Effect: 'Allow',
            Condition: {
              StringLike: {
                'token.actions.githubusercontent.com:sub': [
                  'repo:ASU-CodeDevils/devilbot:ref:refs/heads/main',
                  'repo:ASU-CodeDevils/devilbot:environment:production',
                ],
              },
            },
          }),
        ]),
      },
    })

    template.hasResourceProperties('AWS::IAM::ManagedPolicy', {
      ManagedPolicyName: 'DevilBotDenyDirectProdDeploy',
      PolicyDocument: {
        Statement: Match.arrayWith([
          Match.objectLike({
            Sid: 'DenyDirectProdCloudFormationMutations',
            Effect: 'Deny',
            Action: Match.arrayWith([
              'cloudformation:CreateStack',
              'cloudformation:UpdateStack',
              'cloudformation:DeleteStack',
            ]),
          }),
        ]),
      },
    })

    template.hasOutput('GitHubDeployRoleArn', {})
  })

  test('DevilBotStage configures production stack with IS_DEVELOPMENT=false', () => {
    const app = new cdk.App()
    const stage = new DevilBotStage(app, 'Prod')
    const template = Template.fromStack(stage.stack)

    template.hasResourceProperties('AWS::Lambda::Function', {
      Environment: {
        Variables: Match.objectLike({
          IS_DEVELOPMENT: 'false',
        }),
      },
    })
  })
})
