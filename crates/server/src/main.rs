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
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .context("bind server address")?;
    tracing::info!(address = %config.bind_addr, "server listening");
    axum::serve(listener, discord_server::app())
        .await
        .context("run server")
}
