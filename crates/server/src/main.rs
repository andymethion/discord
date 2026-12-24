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
    let scylla = discord_server::db::scylla::connect_session(&config.scylla_hosts.join(","))
        .await
        .context("connect to ScyllaDB")?;
    discord_server::db::scylla::run_scylla_schema(&scylla)
        .await
        .context("run ScyllaDB schema")?;
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .context("bind server address")?;
    tracing::info!(address = %config.bind_addr, "server listening");
    axum::serve(
        listener,
        discord_server::app(discord_server::AppState {
            pool,
            config,
            scylla: Some(std::sync::Arc::new(scylla)),
        }),
    )
    .await
    .context("run server")
}
