pub(crate) mod init;
pub(crate) mod login;
pub(crate) mod whoami;

use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    Login,
    Whoami,
    Init {
        #[command(subcommand)]
        platform: init::Command,
    },
}

pub(crate) async fn run(
    command: Command,
    http: &reqwest::Client,
    api_base_url: &str,
) -> anyhow::Result<()> {
    match command {
        Command::Login => login::run(http, api_base_url).await,
        Command::Whoami => whoami::run(http, api_base_url).await,
        Command::Init { platform } => init::run(http, api_base_url, platform).await,
    }
}
