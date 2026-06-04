use anyhow::Context;
use clap::Args as ClapArgs;
use serde::{Deserialize, Serialize};

use crate::{api_url, load_config};

#[derive(Debug, ClapArgs)]
pub(crate) struct Args {
    #[arg(long)]
    bundle_id: String,

    #[arg(long)]
    project_name: Option<String>,

    #[arg(long)]
    app_name: Option<String>,

    #[arg(long)]
    entitlement: Option<String>,

    #[arg(long)]
    product_id: Option<String>,

    #[arg(long)]
    apple_product_id: Option<String>,

    #[arg(long)]
    webhook_url: Option<String>,
}

pub(crate) async fn run(
    http: &reqwest::Client,
    api_base_url: &str,
    args: Args,
) -> anyhow::Result<()> {
    let config = load_config()?;
    let access_token = config
        .access_token
        .as_deref()
        .context("not logged in; run `brb login` first")?;
    let base_url = config.api_base_url.as_deref().unwrap_or(api_base_url);

    let request = InitIosRequest {
        bundle_id: args.bundle_id,
        project_name: args.project_name,
        app_name: args.app_name,
        entitlement: args.entitlement,
        product_id: args.product_id,
        apple_product_id: args.apple_product_id,
        webhook_url: args.webhook_url,
    };

    let response = http
        .post(api_url(base_url, "/setup/ios"))
        .bearer_auth(access_token)
        .json(&request)
        .send()
        .await
        .context("failed to contact BRB API; is the server running?")?
        .error_for_status()
        .context("BRB API could not set up iOS billing")?
        .json::<InitIosResponse>()
        .await
        .context("BRB API returned an invalid init response")?;

    println!("Initialized iOS billing for {}", response.bundle_id);

    if let Some(project_id) = response.project_id {
        println!("Project: {project_id}");
    }

    if let Some(app_id) = response.app_id {
        println!("App: {app_id}");
    }

    if !response.next_steps.is_empty() {
        println!();
        println!("Next steps:");
        for step in response.next_steps {
            println!("- {step}");
        }
    }

    Ok(())
}

#[derive(Debug, Serialize)]
struct InitIosRequest {
    bundle_id: String,
    project_name: Option<String>,
    app_name: Option<String>,
    entitlement: Option<String>,
    product_id: Option<String>,
    apple_product_id: Option<String>,
    webhook_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct InitIosResponse {
    bundle_id: String,
    project_id: Option<String>,
    app_id: Option<String>,
    next_steps: Vec<String>,
}
