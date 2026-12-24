use discord_client::auth_screen::AuthScreen;
use gpui::{px, size, App, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions};
use gpui_platform::application;

fn server_url() -> String {
    std::env::var("DISCORD_SERVER_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into())
}

fn check_server(base_url: &str) -> String {
    match discord_core::health::check_health(base_url) {
        Ok(response) => format!("Server: {}", response.status),
        Err(_) => "Server unreachable".to_string(),
    }
}

fn main() {
    let _ = dotenvy::dotenv();
    application().run(|cx: &mut App| {
        let base_url = server_url();
        let initial_status = check_server(&base_url);
        let bounds = Bounds::centered(None, size(px(1100.0), px(700.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| AuthScreen::new(cx, base_url.clone(), initial_status.clone())),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
