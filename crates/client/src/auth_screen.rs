use crate::auth_api;
use crate::auth_form::{validate_sign_in, validate_sign_up};
use crate::device_keys::{generate_device_keys, DeviceKeyPair};
use crate::session_store::{default_store, SessionStore, StoredSession};
use crate::text_input::TextInput;
use discord_core::auth::{RegisterDeviceRequest, RegisterRequest, UserSummary};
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
    session: Option<StoredSession>,
    store: Box<dyn SessionStore>,
    server_url: String,
}

impl AuthScreen {
    pub fn new(cx: &mut Context<Self>, server_url: String, initial_status: String) -> Self {
        let mut screen = Self {
            mode: AuthMode::SignIn,
            email: cx.new(|cx| TextInput::new(cx, "Email")),
            username: cx.new(|cx| TextInput::new(cx, "Username")),
            password: cx.new(|cx| TextInput::new(cx, "Password")),
            confirm_password: cx.new(|cx| TextInput::new(cx, "Confirm password")),
            status: initial_status.clone(),
            user: None,
            session: None,
            store: default_store(),
            server_url,
        };
        screen.restore_session(initial_status);
        screen
    }

    fn restore_session(&mut self, fallback_status: String) {
        let stored = match self.store.load() {
            Ok(Some(stored)) => stored,
            _ => {
                self.status = fallback_status;
                return;
            }
        };

        if let Ok(user) = auth_api::me(&self.server_url, &stored.access_token) {
            self.status = format!("Signed in as {}", user.display_name);
            self.user = Some(user);
            let access_token = stored.access_token.clone();
            self.session = Some(stored);
            self.ensure_device_registered(&access_token);
            return;
        }

        match auth_api::refresh(&self.server_url, &stored.refresh_token) {
            Ok(pair) => {
                let restored = StoredSession {
                    access_token: pair.access_token,
                    refresh_token: pair.refresh_token,
                    user: pair.user.clone(),
                };
                let _ = self.store.save(&restored);
                self.status = format!("Signed in as {}", pair.user.display_name);
                self.user = Some(pair.user);
                let access_token = restored.access_token.clone();
                self.session = Some(restored);
                self.ensure_device_registered(&access_token);
            }
            Err(_) => {
                let _ = self.store.clear();
                self.status = fallback_status;
            }
        }
    }

    fn ensure_device_registered(&mut self, access_token: &str) {
        let keys = match DeviceKeyPair::load_from_keyring() {
            Ok(Some(_keys)) => return,
            Ok(None) => {
                let keys = generate_device_keys();
                if let Err(error) = keys.save_to_keyring() {
                    self.status = format!("device key storage failed: {error}");
                    return;
                }
                keys
            }
            Err(error) => {
                self.status = format!("device keys unavailable: {error}");
                return;
            }
        };

        let request = RegisterDeviceRequest {
            name: format!("{} desktop", std::env::consts::OS),
            signing_public_key: keys.signing_public_key().to_string(),
            encryption_public_key: keys.encryption_public_key().to_string(),
        };
        if let Err(error) =
            crate::auth_api::register_device(&self.server_url, access_token, &request)
        {
            self.status = format!("{} (device registration failed: {error})", self.status);
        }
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &self.session {
            let _ = auth_api::logout(&self.server_url, &session.refresh_token);
        }
        let _ = self.store.clear();
        self.session = None;
        self.user = None;
        self.status = "Signed out".to_string();
        cx.notify();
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
                let stored = StoredSession {
                    access_token: response.access_token,
                    refresh_token: response.refresh_token,
                    user: response.user.clone(),
                };
                let _ = self.store.save(&stored);
                let access_token = stored.access_token.clone();
                self.session = Some(stored);
                self.status = format!("Signed in as {}", response.user.display_name);
                self.user = Some(response.user);
                self.ensure_device_registered(&access_token);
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
                )
                .child(
                    div()
                        .id("sign-out")
                        .px_4()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0x5865f2))
                        .on_click(cx.listener(|screen, _, _, cx| screen.sign_out(cx)))
                        .child("Sign out"),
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
