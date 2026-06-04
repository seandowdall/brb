mod commands;

use anyhow::Context;
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const DEFAULT_API_BASE_URL: &str = "http://127.0.0.1:3000";

#[derive(Debug, Parser)]
#[command(name = "brb")]
#[command(about = "Local command-line client for the BRB API.")]
struct Cli {
    #[arg(long, env = "BRB_API_BASE_URL", default_value = DEFAULT_API_BASE_URL)]
    api_base_url: String,

    #[command(subcommand)]
    command: commands::Command,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub(crate) struct Config {
    pub(crate) api_base_url: Option<String>,
    pub(crate) access_token: Option<String>,
    pub(crate) email: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct StartLoginResponse {
    pub(crate) authorization_url: String,
    pub(crate) state: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CompleteLoginResponse {
    pub(crate) token: String,
    pub(crate) email: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MeResponse {
    pub(crate) email: Option<String>,
    pub(crate) external_id: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let http = reqwest::Client::new();

    commands::run(cli.command, &http, &cli.api_base_url).await
}

pub(crate) fn api_url(base_url: &str, path: &str) -> String {
    format!("{}{}", base_url.trim_end_matches('/'), path)
}

fn config_path() -> anyhow::Result<PathBuf> {
    let config_dir = dirs::config_dir().context("could not find an OS config directory")?;
    Ok(config_dir.join("brb").join("config.json"))
}

pub(crate) fn load_config() -> anyhow::Result<Config> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(Config::default());
    }

    let data = fs::read_to_string(&path)
        .with_context(|| format!("failed to read config from {}", path.display()))?;
    serde_json::from_str(&data).with_context(|| format!("invalid config at {}", path.display()))
}

pub(crate) fn save_config(config: &Config) -> anyhow::Result<()> {
    let path = config_path()?;
    let parent = path
        .parent()
        .context("config path unexpectedly has no parent directory")?;

    fs::create_dir_all(parent)
        .with_context(|| format!("failed to create config directory {}", parent.display()))?;
    fs::write(&path, serde_json::to_vec_pretty(config)?)
        .with_context(|| format!("failed to write config to {}", path.display()))?;

    Ok(())
}
