use sqlx::{Executor, PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

pub type DbPool = PgPool;

pub async fn connect(database_url: &str) -> Result<DbPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
}

pub async fn run_migrations(pool: &DbPool) -> anyhow::Result<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

pub async fn health_check(pool: &DbPool) -> Result<(), sqlx::Error> {
    pool.execute("select 1").await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AuthCustomer {
    pub id: Uuid,
    pub external_id: String,
    pub email: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CompletedCliLogin {
    pub session_token: Uuid,
    pub email: Option<String>,
}

pub async fn create_cli_oauth_login(pool: &DbPool, state: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        insert into cli_oauth_logins (state)
        values ($1)
        on conflict (state) do nothing
        "#,
    )
    .bind(state)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn upsert_github_customer(
    pool: &DbPool,
    github_user_id: i64,
    email: Option<&str>,
) -> Result<AuthCustomer, sqlx::Error> {
    let id = Uuid::new_v4();
    let external_id = format!("github:{github_user_id}");

    sqlx::query_as::<_, (Uuid, String, Option<String>)>(
        r#"
        insert into customers (id, external_id, email)
        values ($1, $2, $3)
        on conflict (external_id) do update
        set email = coalesce(excluded.email, customers.email)
        returning id, external_id, email
        "#,
    )
    .bind(id)
    .bind(external_id)
    .bind(email)
    .fetch_one(pool)
    .await
    .map(|(id, external_id, email)| AuthCustomer {
        id,
        external_id,
        email,
    })
}

pub async fn complete_cli_oauth_login(
    pool: &DbPool,
    state: &str,
    customer_id: Uuid,
) -> Result<Uuid, sqlx::Error> {
    let session_token = Uuid::new_v4();

    let mut tx = pool.begin().await?;

    sqlx::query(
        r#"
        insert into sessions (token, customer_id)
        values ($1, $2)
        "#,
    )
    .bind(session_token)
    .bind(customer_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        update cli_oauth_logins
        set customer_id = $2, session_token = $3, completed_at = now()
        where state = $1
        "#,
    )
    .bind(state)
    .bind(customer_id)
    .bind(session_token)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(session_token)
}

pub async fn get_completed_cli_login(
    pool: &DbPool,
    state: &str,
) -> Result<Option<CompletedCliLogin>, sqlx::Error> {
    sqlx::query_as::<_, (Uuid, Option<String>)>(
        r#"
        select l.session_token, c.email
        from cli_oauth_logins l
        join customers c on c.id = l.customer_id
        where l.state = $1 and l.session_token is not null
        "#,
    )
    .bind(state)
    .fetch_optional(pool)
    .await
    .map(|row| {
        row.map(|(session_token, email)| CompletedCliLogin {
            session_token,
            email,
        })
    })
}

pub async fn customer_for_session(
    pool: &DbPool,
    token: Uuid,
) -> Result<Option<AuthCustomer>, sqlx::Error> {
    sqlx::query_as::<_, (Uuid, String, Option<String>)>(
        r#"
        select c.id, c.external_id, c.email
        from sessions s
        join customers c on c.id = s.customer_id
        where s.token = $1
        "#,
    )
    .bind(token)
    .fetch_optional(pool)
    .await
    .map(|row| {
        row.map(|(id, external_id, email)| AuthCustomer {
            id,
            external_id,
            email,
        })
    })
}

#[derive(Debug, Clone)]
pub struct InitIosSetupInput {
    pub customer_id: Uuid,
    pub bundle_id: String,
    pub project_name: Option<String>,
    pub app_name: Option<String>,
    pub entitlement: Option<String>,
    pub product_id: Option<String>,
    pub apple_product_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InitIosSetup {
    pub bundle_id: String,
    pub project_id: Uuid,
    pub app_id: Uuid,
    pub entitlement_id: Uuid,
    pub product_id: Uuid,
    pub offering_id: Uuid,
}

pub async fn init_ios_setup(
    pool: &DbPool,
    input: InitIosSetupInput,
) -> Result<InitIosSetup, sqlx::Error> {
    let project_key = input.bundle_id.clone();
    let project_name = input
        .project_name
        .unwrap_or_else(|| input.bundle_id.clone());
    let app_name = input
        .app_name
        .unwrap_or_else(|| format!("{project_name} iOS"));
    let entitlement_key = input.entitlement.unwrap_or_else(|| "pro".to_string());
    let product_key = input
        .product_id
        .unwrap_or_else(|| format!("{entitlement_key}_monthly"));
    let apple_product_id = input
        .apple_product_id
        .unwrap_or_else(|| format!("{}.{}.monthly", input.bundle_id, entitlement_key));
    let product_period = infer_product_period(&product_key, &apple_product_id);
    let offering_key = "default";

    let mut tx = pool.begin().await?;

    let project_id = sqlx::query_as::<_, (Uuid,)>(
        r#"
        insert into projects (id, customer_id, key, name)
        values ($1, $2, $3, $4)
        on conflict (customer_id, key) do update
        set name = coalesce(nullif(projects.name, ''), excluded.name),
            updated_at = now()
        returning id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(input.customer_id)
    .bind(&project_key)
    .bind(&project_name)
    .fetch_one(&mut *tx)
    .await?
    .0;

    let app_id = sqlx::query_as::<_, (Uuid,)>(
        r#"
        insert into apps (id, project_id, platform, bundle_id, name, billing_mode)
        values ($1, $2, 'ios', $3, $4, 'mock')
        on conflict (project_id, platform, bundle_id) do update
        set name = coalesce(nullif(apps.name, ''), excluded.name),
            updated_at = now()
        returning id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(project_id)
    .bind(&input.bundle_id)
    .bind(&app_name)
    .fetch_one(&mut *tx)
    .await?
    .0;

    let entitlement_id = sqlx::query_as::<_, (Uuid,)>(
        r#"
        insert into entitlements (id, app_id, key)
        values ($1, $2, $3)
        on conflict (app_id, key) do update
        set updated_at = now()
        returning id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(app_id)
    .bind(&entitlement_key)
    .fetch_one(&mut *tx)
    .await?
    .0;

    let product_id = sqlx::query_as::<_, (Uuid,)>(
        r#"
        insert into products (
            id,
            app_id,
            key,
            store,
            store_product_id,
            billing_provider,
            apple_product_id,
            period,
            entitlement_id
        )
        values ($1, $2, $3, 'apple_app_store', $4, 'mock', $4, $5, $6)
        on conflict (app_id, key) do update
        set store_product_id = products.store_product_id,
            apple_product_id = products.apple_product_id,
            updated_at = now()
        returning id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(app_id)
    .bind(&product_key)
    .bind(&apple_product_id)
    .bind(product_period)
    .bind(entitlement_id)
    .fetch_one(&mut *tx)
    .await?
    .0;

    let offering_id = sqlx::query_as::<_, (Uuid,)>(
        r#"
        insert into offerings (id, app_id, key)
        values ($1, $2, $3)
        on conflict (app_id, key) do update
        set updated_at = now()
        returning id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(app_id)
    .bind(offering_key)
    .fetch_one(&mut *tx)
    .await?
    .0;

    sqlx::query(
        r#"
        insert into offering_products (offering_id, product_id)
        values ($1, $2)
        on conflict (offering_id, product_id) do nothing
        "#,
    )
    .bind(offering_id)
    .bind(product_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(InitIosSetup {
        bundle_id: input.bundle_id,
        project_id,
        app_id,
        entitlement_id,
        product_id,
        offering_id,
    })
}

fn infer_product_period(product_key: &str, apple_product_id: &str) -> Option<&'static str> {
    if product_key.contains("year") || apple_product_id.contains("year") {
        Some("year")
    } else if product_key.contains("month") || apple_product_id.contains("month") {
        Some("month")
    } else {
        None
    }
}
