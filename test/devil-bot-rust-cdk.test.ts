import * as cdk from 'aws-cdk-lib'
import { Match, Template } from 'aws-cdk-lib/assertions'
import { Code, CodeConfig } from 'aws-cdk-lib/aws-lambda'
import { DevilBotRustCdkStack } from '../lib/devil-bot-rust-cdk-stack'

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

describe('DevilBotRustCdkStack', () => {
  test('creates Lambda function, IAM role, DynamoDB table, LogGroup, and API Gateway', () => {
    const app = new cdk.App()
    const stack = new DevilBotRustCdkStack(app, 'RustLambda')
    const template = Template.fromStack(stack)

    template.hasResourceProperties('AWS::IAM::Role', {
      AssumeRolePolicyDocument: {
        Statement: [
          {
            Action: 'sts:AssumeRole',
            Effect: 'Allow',
            Principal: {
              Service: 'lambda.amazonaws.com',
            },
          },
        ],
        Version: '2012-10-17',
      },
    })

    template.hasResourceProperties('AWS::Lambda::Function', {
      Architectures: ['x86_64'],
      Description:
        'Deploying a Rust function on Lambda using the custom runtime to back our Slack bot endpoint.',
      Environment: {
        Variables: Match.objectLike({
          RUST_BACKTRACE: '1',
          DISCORD_BOT_TOKEN: Match.anyValue(),
          DISCORD_PUBLIC_KEY: Match.anyValue(),
          BOUNTY_TABLE_NAME: Match.anyValue(),
          IS_DEVELOPMENT: 'true',
          TEST_CHANNEL_ID: 'C0351GJ62Q0',
          INTROS_CHANNEL_ID: 'CMGU8033K',
          DEVILBOT_DEV_CHANNEL_ID: Match.anyValue(),
        }),
      },
      Handler: 'bootstrap',
      Runtime: 'provided.al2023',
    })

    template.resourceCountIs('AWS::DynamoDB::Table', 2)
    template.hasResourceProperties('AWS::DynamoDB::Table', {
      KeySchema: [
        {
          AttributeName: 'user_id',
          KeyType: 'HASH',
        },
      ],
      BillingMode: 'PAY_PER_REQUEST',
    })

    template.hasResourceProperties('AWS::Logs::LogGroup', {
      RetentionInDays: 1,
    })

    template.resourceCountIs('AWS::ApiGateway::RestApi', 1)
  })

  test('sets IS_DEVELOPMENT to false for production stacks', () => {
    const app = new cdk.App()
    const prodStack = new DevilBotRustCdkStack(app, 'ProdStack', {
      isDevelopment: false,
    })
    const template = Template.fromStack(prodStack)

    template.hasResourceProperties('AWS::Lambda::Function', {
      Environment: {
        Variables: Match.objectLike({
          IS_DEVELOPMENT: 'false',
        }),
      },
    })
  })
})
