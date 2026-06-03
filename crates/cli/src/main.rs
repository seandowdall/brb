use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::time::sleep;

const DEFAULT_API_BASE_URL: &str = "http://127.0.0.1:3000";

#[derive(Debug, Parser)]
#[command(name = "brb")]
#[command(about = "Local command-line client for the BRB API.")]
struct Cli {
    #[arg(long, env = "BRB_API_BASE_URL", default_value = DEFAULT_API_BASE_URL)]
    api_base_url: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Login,
    Whoami,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct Config {
    api_base_url: Option<String>,
    access_token: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StartLoginResponse {
    authorization_url: String,
    state: String,
}

#[derive(Debug, Deserialize)]
struct CompleteLoginResponse {
    token: String,
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MeResponse {
    email: Option<String>,
    external_id: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let http = reqwest::Client::new();

    match cli.command {
        Command::Login => login(&http, &cli.api_base_url).await,
        Command::Whoami => whoami(&http, &cli.api_base_url).await,
    }
}

async fn login(http: &reqwest::Client, api_base_url: &str) -> anyhow::Result<()> {
    let start_url = api_url(api_base_url, "/auth/github/cli/start");
    let login = http
        .get(start_url)
        .send()
        .await
        .context("failed to contact BRB API; is the server running?")?
        .error_for_status()
        .context("BRB API could not start GitHub login")?
        .json::<StartLoginResponse>()
        .await
        .context("BRB API returned an invalid login response")?;

    println!("Open this GitHub authorization URL:");
    println!("{}", login.authorization_url);
    println!();
    println!("Waiting for login to complete...");

    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        if Instant::now() >= deadline {
            bail!("timed out waiting for GitHub login");
        }

        let complete_url = format!(
            "{}?state={}",
            api_url(api_base_url, "/auth/github/cli/complete"),
            login.state
        );
        let response = http
            .get(complete_url)
            .send()
            .await
            .context("failed while polling BRB API for login completion")?;

        match response.status() {
            StatusCode::OK => {
                let completed = response
                    .json::<CompleteLoginResponse>()
                    .await
                    .context("BRB API returned an invalid completion response")?;
                save_config(&Config {
                    api_base_url: Some(api_base_url.to_string()),
                    access_token: Some(completed.token),
                    email: completed.email.clone(),
                })?;

                match completed.email {
                    Some(email) => println!("Logged in as {email}"),
                    None => println!("Logged in"),
                }
                return Ok(());
            }
            StatusCode::ACCEPTED => sleep(Duration::from_secs(2)).await,
            status => bail!("login polling failed with HTTP {status}"),
        }
    }
}

async fn whoami(http: &reqwest::Client, api_base_url: &str) -> anyhow::Result<()> {
    let config = load_config()?;
    let access_token = config
        .access_token
        .as_deref()
        .context("not logged in; run `brb login` first")?;
    let base_url = config.api_base_url.as_deref().unwrap_or(api_base_url);

    let me = http
        .get(api_url(base_url, "/me"))
        .bearer_auth(access_token)
        .send()
        .await
        .context("failed to contact BRB API; is the server running?")?
        .error_for_status()
        .context("BRB API rejected the saved session; run `brb login` again")?
        .json::<MeResponse>()
        .await
        .context("BRB API returned an invalid whoami response")?;

    match me.email {
        Some(email) => println!("{email}"),
        None => println!("{}", me.external_id),
    }

    Ok(())
}

fn api_url(base_url: &str, path: &str) -> String {
    format!("{}{}", base_url.trim_end_matches('/'), path)
}

fn config_path() -> anyhow::Result<PathBuf> {
    let config_dir = dirs::config_dir().context("could not find an OS config directory")?;
    Ok(config_dir.join("brb").join("config.json"))
}

fn load_config() -> anyhow::Result<Config> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(Config::default());
    }

    let data = fs::read_to_string(&path)
        .with_context(|| format!("failed to read config from {}", path.display()))?;
    serde_json::from_str(&data).with_context(|| format!("invalid config at {}", path.display()))
}

fn save_config(config: &Config) -> anyhow::Result<()> {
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
