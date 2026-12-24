use crate::auth_api;
use crate::text_input::TextInput;
use discord_core::servers::ServerSummary;
use gpui::{
    div, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};

pub struct HomeScreen {
    server_url: String,
    access_token: String,
    servers: Vec<ServerSummary>,
    show_new_server: bool,
    encrypted: bool,
    name_input: Entity<TextInput>,
    status: String,
}

impl HomeScreen {
    pub fn new(cx: &mut Context<Self>, server_url: String, access_token: String) -> Self {
        let mut screen = Self {
            server_url,
            access_token,
            servers: Vec::new(),
            show_new_server: false,
            encrypted: true,
            name_input: cx.new(|cx| TextInput::new(cx, "Server name")),
            status: "Loading servers...".to_string(),
        };
        screen.refresh_servers();
        screen
    }

    fn refresh_servers(&mut self) {
        match auth_api::list_servers(&self.server_url, &self.access_token) {
            Ok(servers) => {
                let count = servers.len();
                self.servers = servers;
                self.status = if count == 0 {
                    "No servers yet".to_string()
                } else {
                    format!("{count} server(s)")
                };
            }
            Err(error) => self.status = error,
        }
    }

    fn create_server(&mut self, cx: &mut Context<Self>) {
        let name = self
            .name_input
            .read_with(cx, |input, _| input.content().to_string());
        let mode = if self.encrypted {
            "encrypted"
        } else {
            "unencrypted"
        };
        match auth_api::create_server(&self.server_url, &self.access_token, &name, Some(mode)) {
            Ok(created) => {
                self.status = format!("Created {}", created.name);
                self.name_input.update(cx, |input, _| input.clear());
                self.show_new_server = false;
                self.refresh_servers();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }
}

fn labelled_field(label: &'static str, input: Entity<TextInput>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().text_color(rgba(0xa6adc8)).child(label))
        .child(input)
}

impl Render for HomeScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut server_list = div().flex().flex_col().gap_1();
        for server in &self.servers {
            server_list = server_list.child(
                div()
                    .id(server.id.clone())
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgba(0xffffff22))
                    .child(format!("{} ({})", server.name, server.encryption_mode)),
            );
        }
        if self.servers.is_empty() {
            server_list = server_list.child(
                div()
                    .text_sm()
                    .text_color(rgba(0xa6adc8))
                    .child("No servers yet"),
            );
        }

        let mut sidebar = div()
            .w_64()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .border_r_1()
            .border_color(rgba(0xffffff22))
            .child(div().text_xl().child("Servers"))
            .child(server_list)
            .child(
                div()
                    .id("new-server-toggle")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0x5865f2))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.show_new_server = !screen.show_new_server;
                        cx.notify();
                    }))
                    .child("New server"),
            );

        if self.show_new_server {
            sidebar = sidebar
                .child(labelled_field("Name", self.name_input.clone()))
                .child(
                    div()
                        .id("toggle-encryption-mode")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.encrypted = !screen.encrypted;
                            cx.notify();
                        }))
                        .child(if self.encrypted {
                            "End-to-end encrypted: On"
                        } else {
                            "End-to-end encrypted: Off"
                        }),
                )
                .child(
                    div()
                        .id("create-server")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0x5865f2))
                        .on_click(cx.listener(|screen, _, _, cx| screen.create_server(cx)))
                        .child("Create server"),
                );
        }

        div().size_full().flex().flex_row().child(sidebar).child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(div().text_xl().child("discord"))
                .child(div().text_color(rgba(0xa6adc8)).child("Select a server"))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgba(0xa6adc8))
                        .child(self.status.clone()),
                ),
        )
    }
}
