use discord_server::config::Config;

#[tokio::main]
async fn main() {
    let config = Config::from_env().expect("invalid server configuration");
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .expect("bind server address");
    axum::serve(listener, discord_server::app())
        .await
        .expect("run server");
}
