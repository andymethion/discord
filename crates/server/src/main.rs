use anyhow::Context;
use discord_server::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env().context("load server configuration")?;
    let pool = discord_server::db::connect_pool(&config.database_url)
        .await
        .context("connect to Postgres")?;
    discord_server::db::run_migrations(&pool)
        .await
        .context("run database migrations")?;
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .context("bind server address")?;
    tracing::info!(address = %config.bind_addr, "server listening");
    axum::serve(
        listener,
        discord_server::app(discord_server::AppState { pool, config }),
    )
    .await
    .context("run server")
}
