import { RemovalPolicy, Stack, StackProps } from 'aws-cdk-lib'
import { Construct } from 'constructs'
import { Architecture, Code, Function, Runtime } from 'aws-cdk-lib/aws-lambda'
import { LambdaRestApi } from 'aws-cdk-lib/aws-apigateway'
import { AttributeType, BillingMode, Table } from 'aws-cdk-lib/aws-dynamodb'
import { LogGroup, RetentionDays } from 'aws-cdk-lib/aws-logs'

export interface DevilBotRustCdkStackProps extends StackProps {
  /**
   * When true, restricts bot responses to the test channel and skips
   * production-only side effects such as workspace onboarding DMs.
   * Defaults to true to prevent accidental production broadcasts.
   */
  readonly isDevelopment?: boolean
}

export class DevilBotRustCdkStack extends Stack {
  public readonly rustSlackLambda: Function
  public readonly bunsTable: Table
  public readonly bountyTable: Table
  public readonly api: LambdaRestApi

  constructor(scope: Construct, id: string, props?: DevilBotRustCdkStackProps) {
    super(scope, id, props)

    const isDevelopment = props?.isDevelopment ?? true
    const tableRemovalPolicy = isDevelopment
      ? RemovalPolicy.DESTROY
      : RemovalPolicy.RETAIN

    // DynamoDB table for holding persistent buns counts that the Lambda calls into.
    this.bunsTable = new Table(this, 'buns-table', {
      partitionKey: {
        name: 'user_id',
        type: AttributeType.STRING,
      },
      billingMode: BillingMode.PAY_PER_REQUEST,
      removalPolicy: tableRemovalPolicy,
    })

    // DynamoDB table for manually tracked member bounty point totals (/bounty leaderboard).
    this.bountyTable = new Table(this, 'bounty-table', {
      partitionKey: {
        name: 'user_id',
        type: AttributeType.STRING,
      },
      billingMode: BillingMode.PAY_PER_REQUEST,
      removalPolicy: tableRemovalPolicy,
    })

    // Explicit CloudWatch LogGroup with short retention to keep log costs low.
    const logGroup = new LogGroup(this, 'rust-slack-lambda-logs', {
      retention: RetentionDays.ONE_DAY,
      removalPolicy: RemovalPolicy.DESTROY,
    })

    // Lambda function that wraps the compiled Rust bootstrap binary.
    this.rustSlackLambda = new Function(this, 'rust-slack-lambda', {
      description:
        'Deploying a Rust function on Lambda using the custom runtime to back our Slack bot endpoint.',
      code: Code.fromAsset(
        'resources/target/x86_64-unknown-linux-musl/release/lambda',
      ),
      runtime: Runtime.PROVIDED_AL2023,
      architecture: Architecture.X86_64,
      handler: 'bootstrap',
      logGroup,
      environment: {
        // Fill in your personal app's tokens below when testing (remove them before creating a PR)
        RUST_BACKTRACE: '1',
        SLACK_API_BOT_TOKEN: process.env.SLACK_API_BOT_TOKEN ?? '',
        SLACK_API_USER_TOKEN: process.env.SLACK_API_USER_TOKEN ?? '',
        DISCORD_BOT_TOKEN: process.env.DISCORD_BOT_TOKEN ?? '',
        DISCORD_PUBLIC_KEY: process.env.DISCORD_PUBLIC_KEY ?? '',
        BUNS_TABLE_NAME: this.bunsTable.tableName,
        BOUNTY_TABLE_NAME: this.bountyTable.tableName,
        IS_DEVELOPMENT: String(isDevelopment),
        TEST_CHANNEL_ID: 'C0351GJ62Q0',
        INTROS_CHANNEL_ID: 'CMGU8033K',
        DEVILBOT_DEV_CHANNEL_ID: process.env.DEVILBOT_DEV_CHANNEL_ID ?? '',
      },
    })

    // Grant DynamoDB access to the Lambda execution role.
    this.bunsTable.grantReadWriteData(this.rustSlackLambda)
    this.bountyTable.grantReadData(this.rustSlackLambda)

    // Defines an API Gateway REST API resource backed by the "rust-slack-lambda" function.
    this.api = new LambdaRestApi(this, 'RustSlackEndpoint', {
      handler: this.rustSlackLambda,
    })
  }
}
