mod ios;

use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    Ios(ios::Args),
}

pub(crate) async fn run(
    http: &reqwest::Client,
    api_base_url: &str,
    command: Command,
) -> anyhow::Result<()> {
    match command {
        Command::Ios(args) => ios::run(http, api_base_url, args).await,
    }
}
