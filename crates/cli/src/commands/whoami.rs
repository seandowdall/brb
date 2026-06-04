use anyhow::Context;

use crate::{MeResponse, api_url, load_config};

pub(crate) async fn run(http: &reqwest::Client, api_base_url: &str) -> anyhow::Result<()> {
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
