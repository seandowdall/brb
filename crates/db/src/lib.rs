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
