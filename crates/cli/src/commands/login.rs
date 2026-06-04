use anyhow::{Context, bail};
use reqwest::StatusCode;
use std::time::{Duration, Instant};
use tokio::time::sleep;

use crate::{CompleteLoginResponse, Config, StartLoginResponse, api_url, save_config};

pub(crate) async fn run(http: &reqwest::Client, api_base_url: &str) -> anyhow::Result<()> {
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

    let deadline = Instant::now() + Duration::from_mins(3);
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
