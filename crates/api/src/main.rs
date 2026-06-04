use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use brb_db::DbPool;
use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::{Deserialize, Serialize};
use std::{env, net::SocketAddr};
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, fmt};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    db: DbPool,
    github: GithubOAuth,
    http: reqwest::Client,
}

#[derive(Clone)]
struct GithubOAuth {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    postgres: &'static str,
}

#[derive(Serialize)]
struct StartLoginResponse {
    authorization_url: String,
    state: String,
}

#[derive(Deserialize)]
struct CallbackQuery {
    code: String,
    state: String,
}

#[derive(Deserialize)]
struct CompleteLoginQuery {
    state: String,
}

#[derive(Serialize)]
struct CompleteLoginResponse {
    token: String,
    email: Option<String>,
}

#[derive(Serialize)]
struct MeResponse {
    id: String,
    external_id: String,
    email: Option<String>,
}

#[derive(Deserialize)]
struct InitIosRequest {
    bundle_id: String,
    project_name: Option<String>,
    app_name: Option<String>,
    entitlement: Option<String>,
    product_id: Option<String>,
    apple_product_id: Option<String>,
    webhook_url: Option<String>,
}

#[derive(Serialize)]
struct InitIosResponse {
    status: &'static str,
    billing_mode: &'static str,
    bundle_id: String,
    project_id: String,
    app_id: String,
    entitlement_id: String,
    product_id: String,
    offering_id: String,
    next_steps: Vec<String>,
}

#[derive(Deserialize)]
struct GithubTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GithubUserResponse {
    id: i64,
}

#[derive(Deserialize)]
struct GithubEmailResponse {
    email: String,
    primary: bool,
    verified: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .compact()
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://brb:brb@127.0.0.1:5432/brb".to_string());
    let bind_addr: SocketAddr = env::var("BRB_API_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_string())
        .parse()?;

    let github = GithubOAuth {
        client_id: env::var("GITHUB_CLIENT_ID")
            .or_else(|_| env::var("BRB_GITHUB_CLIENT_ID"))
            .expect("GITHUB_CLIENT_ID or BRB_GITHUB_CLIENT_ID must be set"),
        client_secret: env::var("GITHUB_CLIENT_SECRET")
            .or_else(|_| env::var("BRB_GITHUB_CLIENT_SECRET"))
            .expect("GITHUB_CLIENT_SECRET or BRB_GITHUB_CLIENT_SECRET must be set"),
        redirect_uri: env::var("GITHUB_REDIRECT_URI")
            .or_else(|_| env::var("BRB_GITHUB_REDIRECT_URI"))
            .unwrap_or_else(|_| "http://127.0.0.1:3000/auth/github/callback".to_string()),
    };

    let db = brb_db::connect(&database_url).await?;
    brb_db::run_migrations(&db).await?;

    let app = Router::new()
        .route("/health", get(health))
        .route("/auth/github/cli/start", get(start_github_cli_login))
        .route("/auth/github/callback", get(github_callback))
        .route("/auth/github/cli/complete", get(complete_github_cli_login))
        .route("/me", get(me))
        .route("/setup/ios", post(setup_ios))
        .with_state(AppState {
            db,
            github,
            http: reqwest::Client::new(),
        });

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!("brb-api listening on http://{bind_addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    match brb_db::health_check(&state.db).await {
        Ok(()) => (
            StatusCode::OK,
            Json(HealthResponse {
                status: "ok",
                postgres: "ok",
            }),
        ),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse {
                status: "degraded",
                postgres: "unavailable",
            }),
        ),
    }
}

async fn start_github_cli_login(
    State(state): State<AppState>,
) -> Result<Json<StartLoginResponse>, ApiError> {
    let login_state = Uuid::new_v4().to_string();
    brb_db::create_cli_oauth_login(&state.db, &login_state).await?;

    let authorization_url = format!(
        "https://github.com/login/oauth/authorize?client_id={}&redirect_uri={}&scope=read:user%20user:email&state={}",
        state.github.client_id,
        percent_encode(&state.github.redirect_uri),
        login_state
    );

    Ok(Json(StartLoginResponse {
        authorization_url,
        state: login_state,
    }))
}

async fn github_callback(
    State(state): State<AppState>,
    Query(query): Query<CallbackQuery>,
) -> Result<Html<&'static str>, ApiError> {
    let access_token = exchange_github_code(&state.http, &state.github, &query.code).await?;
    let github_user = fetch_github_user(&state.http, &access_token).await?;
    let email = fetch_primary_github_email(&state.http, &access_token).await?;
    let customer =
        brb_db::upsert_github_customer(&state.db, github_user.id, email.as_deref()).await?;

    brb_db::complete_cli_oauth_login(&state.db, &query.state, customer.id).await?;

    Ok(Html(
        "BRB login complete. You can close this tab and return to the CLI.",
    ))
}

async fn complete_github_cli_login(
    State(state): State<AppState>,
    Query(query): Query<CompleteLoginQuery>,
) -> Result<Response, ApiError> {
    match brb_db::get_completed_cli_login(&state.db, &query.state).await? {
        Some(login) => Ok((
            StatusCode::OK,
            Json(CompleteLoginResponse {
                token: login.session_token.to_string(),
                email: login.email,
            }),
        )
            .into_response()),
        None => Ok(StatusCode::ACCEPTED.into_response()),
    }
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<MeResponse>, ApiError> {
    let customer = authenticated_customer(&state.db, &headers).await?;

    Ok(Json(MeResponse {
        id: customer.id.to_string(),
        external_id: customer.external_id,
        email: customer.email,
    }))
}

async fn setup_ios(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<InitIosRequest>,
) -> Result<Json<InitIosResponse>, ApiError> {
    let customer = authenticated_customer(&state.db, &headers).await?;
    let _webhook_url = request.webhook_url;

    let setup = brb_db::init_ios_setup(
        &state.db,
        brb_db::InitIosSetupInput {
            customer_id: customer.id,
            bundle_id: request.bundle_id,
            project_name: request.project_name,
            app_name: request.app_name,
            entitlement: request.entitlement,
            product_id: request.product_id,
            apple_product_id: request.apple_product_id,
        },
    )
    .await?;

    Ok(Json(InitIosResponse {
        status: "ready_for_mock_billing",
        billing_mode: "mock",
        bundle_id: setup.bundle_id,
        project_id: setup.project_id.to_string(),
        app_id: setup.app_id.to_string(),
        entitlement_id: setup.entitlement_id.to_string(),
        product_id: setup.product_id.to_string(),
        offering_id: setup.offering_id.to_string(),
        next_steps: vec![
            "Mock billing is ready for SDK integration.".to_string(),
            "Connect Apple when your App Store Connect app record and prerequisites are ready."
                .to_string(),
        ],
    }))
}

async fn exchange_github_code(
    http: &reqwest::Client,
    github: &GithubOAuth,
    code: &str,
) -> Result<String, ApiError> {
    let response = http
        .post("https://github.com/login/oauth/access_token")
        .header(ACCEPT, "application/json")
        .form(&[
            ("client_id", github.client_id.as_str()),
            ("client_secret", github.client_secret.as_str()),
            ("redirect_uri", github.redirect_uri.as_str()),
            ("code", code),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<GithubTokenResponse>()
        .await?;

    Ok(response.access_token)
}

async fn fetch_github_user(
    http: &reqwest::Client,
    access_token: &str,
) -> Result<GithubUserResponse, ApiError> {
    http.get("https://api.github.com/user")
        .header(USER_AGENT, "brb-api")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {access_token}"))
        .send()
        .await?
        .error_for_status()?
        .json::<GithubUserResponse>()
        .await
        .map_err(ApiError::from)
}

async fn fetch_primary_github_email(
    http: &reqwest::Client,
    access_token: &str,
) -> Result<Option<String>, ApiError> {
    let emails = http
        .get("https://api.github.com/user/emails")
        .header(USER_AGENT, "brb-api")
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {access_token}"))
        .send()
        .await?
        .error_for_status()?
        .json::<Vec<GithubEmailResponse>>()
        .await?;

    Ok(emails
        .into_iter()
        .find(|email| email.primary && email.verified)
        .map(|email| email.email))
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

async fn authenticated_customer(
    db: &brb_db::DbPool,
    headers: &HeaderMap,
) -> Result<brb_db::AuthCustomer, ApiError> {
    let token = bearer_token(headers).ok_or(ApiError::Unauthorized)?;
    let token = Uuid::parse_str(token).map_err(|_| ApiError::Unauthorized)?;

    brb_db::customer_for_session(db, token)
        .await?
        .ok_or(ApiError::Unauthorized)
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .flat_map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![byte as char]
            }
            _ => format!("%{byte:02X}").chars().collect(),
        })
        .collect()
}

#[derive(Debug)]
enum ApiError {
    Db(sqlx::Error),
    Http(reqwest::Error),
    Unauthorized,
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED.into_response(),
            Self::Db(error) => {
                tracing::error!(%error, "database error");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
            Self::Http(error) => {
                tracing::error!(%error, "upstream http error");
                StatusCode::BAD_GATEWAY.into_response()
            }
        }
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
