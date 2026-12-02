use devil_bot_rust::handler;
use lambda_http::{service_fn, Error};
use log::LevelFilter;
use simple_logger::SimpleLogger;

#[tokio::main]
async fn main() -> Result<(), Error> {
    SimpleLogger::new()
        .with_utc_timestamps()
        .with_level(LevelFilter::Info)
        .init()?;

    lambda_http::run(service_fn(handler)).await?;
    Ok(())
}
