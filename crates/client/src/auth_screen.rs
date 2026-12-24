use crate::auth_api;
use crate::auth_form::{validate_sign_in, validate_sign_up};
use crate::text_input::TextInput;
use discord_core::auth::{RegisterRequest, UserSummary};
use gpui::{
    div, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    SignIn,
    SignUp,
}

pub struct AuthScreen {
    mode: AuthMode,
    email: Entity<TextInput>,
    username: Entity<TextInput>,
    password: Entity<TextInput>,
    confirm_password: Entity<TextInput>,
    status: String,
    user: Option<UserSummary>,
    server_url: String,
}

impl AuthScreen {
    pub fn new(cx: &mut Context<Self>, server_url: String, initial_status: String) -> Self {
        Self {
            mode: AuthMode::SignIn,
            email: cx.new(|cx| TextInput::new(cx, "Email")),
            username: cx.new(|cx| TextInput::new(cx, "Username")),
            password: cx.new(|cx| TextInput::new(cx, "Password")),
            confirm_password: cx.new(|cx| TextInput::new(cx, "Confirm password")),
            status: initial_status,
            user: None,
            server_url,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let email = self
            .email
            .read_with(cx, |input, _| input.content().to_string());
        let password = self
            .password
            .read_with(cx, |input, _| input.content().to_string());

        let result = match self.mode {
            AuthMode::SignIn => {
                if let Err(error) = validate_sign_in(&email, &password) {
                    self.status = error;
                    cx.notify();
                    return;
                }
                auth_api::login(&self.server_url, &email, &password)
            }
            AuthMode::SignUp => {
                let username = self
                    .username
                    .read_with(cx, |input, _| input.content().to_string());
                let confirm = self
                    .confirm_password
                    .read_with(cx, |input, _| input.content().to_string());
                if let Err(error) = validate_sign_up(&email, &username, &password, &confirm) {
                    self.status = error;
                    cx.notify();
                    return;
                }
                auth_api::register(
                    &self.server_url,
                    &RegisterRequest {
                        email,
                        username,
                        display_name: None,
                        password,
                    },
                )
            }
        };

        match result {
            Ok(response) => {
                self.status = format!("Signed in as {}", response.user.display_name);
                self.user = Some(response.user);
            }
            Err(error) => {
                self.status = error;
            }
        }
        cx.notify();
    }
}

fn field(label: &'static str, input: Entity<TextInput>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().text_color(rgba(0xa6adc8)).child(label))
        .child(input)
}

impl Render for AuthScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .bg(rgba(0x1e1e2e))
            .text_color(rgba(0xffffff));

        if let Some(user) = &self.user {
            return root
                .child(div().text_xl().child("discord"))
                .child(div().child(format!("Signed in as {}", user.display_name)))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgba(0xa6adc8))
                        .child(self.status.clone()),
                );
        }

        let mut form = root
            .child(div().text_xl().child("discord"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("sign-in-tab")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if self.mode == AuthMode::SignIn {
                                rgba(0x5865f2)
                            } else {
                                rgba(0xffffff22)
                            })
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.mode = AuthMode::SignIn;
                                cx.notify();
                            }))
                            .child("Sign in"),
                    )
                    .child(
                        div()
                            .id("sign-up-tab")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if self.mode == AuthMode::SignUp {
                                rgba(0x5865f2)
                            } else {
                                rgba(0xffffff22)
                            })
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.mode = AuthMode::SignUp;
                                cx.notify();
                            }))
                            .child("Create account"),
                    ),
            )
            .child(
                div()
                    .w_80()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field("Email", self.email.clone())),
            );

        if self.mode == AuthMode::SignUp {
            form = form.child(
                div()
                    .w_80()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field("Username", self.username.clone())),
            );
        }

        form = form.child(
            div()
                .w_80()
                .flex()
                .flex_col()
                .gap_3()
                .child(field("Password", self.password.clone())),
        );

        if self.mode == AuthMode::SignUp {
            form = form.child(
                div()
                    .w_80()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field("Confirm password", self.confirm_password.clone())),
            );
        }

        form.child(
            div()
                .id("submit-auth")
                .px_4()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .bg(rgba(0x5865f2))
                .on_click(cx.listener(|screen, _, _, cx| screen.submit(cx)))
                .child(if self.mode == AuthMode::SignIn {
                    "Sign in"
                } else {
                    "Create account"
                }),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgba(0xa6adc8))
                .child(self.status.clone()),
        )
    }
}
