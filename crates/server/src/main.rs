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

    let (events_tx, _) = tokio::sync::broadcast::channel(256);
    let valkey_client =
        redis::Client::open(config.valkey_url.clone()).context("open Valkey client")?;
    let valkey_connection = valkey_client
        .get_multiplexed_async_connection()
        .await
        .context("connect to Valkey")?;
    discord_server::realtime::start_valkey_forwarder(valkey_client.clone(), events_tx.clone())
        .await
        .context("start Valkey forwarder")?;

    let s3 = discord_server::db::s3::build_s3_client(&config);
    if let Some(client) = &s3 {
        discord_server::db::s3::ensure_bucket(client, &config.s3_bucket)
            .await
            .context("ensure attachment bucket exists")?;
    }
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
            events_tx,
            valkey: Some(valkey_connection),
            s3,
        }),
    )
    .await
    .context("run server")
}
