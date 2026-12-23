use anyhow::Context;
use discord_server::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env().context("load server configuration")?;
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .context("bind server address")?;
    axum::serve(listener, discord_server::app())
        .await
        .context("run server")
}
