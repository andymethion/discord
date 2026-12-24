use gpui::{
    div, px, rgb, size, App, AppContext, Bounds, Context, IntoElement, ParentElement, Render,
    SharedString, Styled, TaskExt, Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;

struct RootView {
    title: SharedString,
    server_status: SharedString,
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .justify_center()
            .items_center()
            .bg(rgb(0x1e1e2e))
            .text_color(rgb(0xffffff))
            .child(div().text_xl().child(self.title.clone()))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0xa6adc8))
                    .child(self.server_status.clone()),
            )
    }
}

fn check_server() -> String {
    let base_url =
        std::env::var("DISCORD_SERVER_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
    match discord_core::health::check_health(&base_url) {
        Ok(response) => format!("Server: {}", response.status),
        Err(_) => "Server unreachable".to_string(),
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let server_status: SharedString = check_server().into();
        let bounds = Bounds::centered(None, size(px(500.0), px(500.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|_| RootView {
                    title: "discord".into(),
                    server_status: server_status.clone(),
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
