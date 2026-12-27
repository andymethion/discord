use crate::auth_api;
use crate::auth_form::{validate_sign_in, validate_sign_up};
use crate::device_keys::{generate_device_keys, DeviceKeyPair};
use crate::session_store::{default_store, SessionStore, StoredSession};
use crate::text_input::TextInput;
use discord_core::auth::{RegisterDeviceRequest, RegisterRequest, UserSummary};
use gpui::{
    div, px, rgba, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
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
    recovery_input: Entity<TextInput>,
    profile_name_input: Entity<TextInput>,
    status_input: Entity<TextInput>,
    notifications_mode: crate::client_notifications::NotificationsMode,
    avatar_path_input: Entity<TextInput>,
    device_keys_missing: bool,
    status: String,
    recovery_phrase: Option<String>,
    devices: Vec<discord_core::auth::DeviceSummary>,
    show_devices: bool,
    show_profile_settings: bool,
    home: Option<Entity<crate::home_screen::HomeScreen>>,
    user: Option<UserSummary>,
    session: Option<StoredSession>,
    store: Box<dyn SessionStore>,
    server_url: String,
}

impl AuthScreen {
    pub fn new(cx: &mut Context<Self>, server_url: String, initial_status: String) -> Self {
        let device_keys_missing = !matches!(DeviceKeyPair::load_from_keyring(), Ok(Some(_)));
        let mut screen = Self {
            mode: AuthMode::SignIn,
            email: cx.new(|cx| TextInput::new(cx, "Email")),
            username: cx.new(|cx| TextInput::new(cx, "Username")),
            password: cx.new(|cx| TextInput::new(cx, "Password")),
            confirm_password: cx.new(|cx| TextInput::new(cx, "Confirm password")),
            recovery_input: cx.new(|cx| TextInput::new(cx, "Recovery phrase")),
            profile_name_input: cx.new(|cx| TextInput::new(cx, "Display name")),
            status_input: cx.new(|cx| TextInput::new(cx, "Status")),
            notifications_mode: crate::client_notifications::load_notifications_mode(),
            avatar_path_input: cx.new(|cx| TextInput::new(cx, "Avatar image file path")),
            device_keys_missing,
            status: initial_status.clone(),
            recovery_phrase: None,
            devices: Vec::new(),
            show_devices: false,
            show_profile_settings: false,
            home: None,
            user: None,
            session: None,
            store: default_store(),
            server_url,
        };
        screen.restore_session(initial_status);
        screen
    }

    /// Test support: enter the signed-in state without a keychain or
    /// network round-trip so captures can render that branch.
    #[cfg(test)]
    pub(crate) fn seed_signed_in_for_test(&mut self, user: UserSummary, session: StoredSession) {
        self.user = Some(user);
        self.session = Some(session);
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
                let expires_at_ms = Some(crate::home_screen::token_expiry_ms(
                    crate::home_screen::now_ms(),
                    pair.expires_in,
                ));
                let restored = StoredSession {
                    access_token: pair.access_token,
                    refresh_token: pair.refresh_token,
                    expires_at_ms,
                    device_id: stored.device_id.clone(),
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
            Ok(Some(keys)) => {
                self.device_keys_missing = false;
                if let Some(device_id) = self.session.as_ref().and_then(|s| s.device_id.clone()) {
                    self.publish_key_package(&keys, access_token, &device_id);
                }
                return;
            }
            Ok(None) => {
                match crate::auth_api::get_recovery_vault(&self.server_url, access_token) {
                    Ok(Some(_ciphertext)) => {
                        self.device_keys_missing = true;
                        self.status =
                            "Enter your recovery phrase to restore this device".to_string();
                        return;
                    }
                    Ok(None) => {}
                    Err(error) => {
                        self.status = format!("could not check for a recovery vault: {error}");
                        return;
                    }
                }
                let keys = generate_device_keys();
                if let Err(error) = keys.save_to_keyring() {
                    self.status = format!("device key storage failed: {error}");
                    return;
                }
                self.device_keys_missing = false;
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
        match crate::auth_api::register_device(&self.server_url, access_token, &request) {
            Ok(summary) => {
                let device_id = summary.id.clone();
                self.attach_device_id(summary.id);
                self.publish_key_package(&keys, access_token, &device_id);
            }
            Err(error) => {
                self.status = format!("{} (device registration failed: {error})", self.status);
            }
        }
    }

    fn publish_key_package(&mut self, keys: &DeviceKeyPair, access_token: &str, device_id: &str) {
        let user_id = self
            .user
            .as_ref()
            .map(|user| user.id.clone())
            .unwrap_or_default();
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    return;
                }
            };
        let (key_package, hash_ref) =
            match crate::mls_keys::generate_key_package(&provider, &user_id, keys) {
                Ok(generated) => generated,
                Err(error) => {
                    self.status = format!("key package generation failed: {error}");
                    return;
                }
            };
        if let Err(error) = crate::auth_api::publish_key_package(
            &self.server_url,
            access_token,
            device_id,
            &key_package,
            &hash_ref,
        ) {
            self.status = format!("{} (key package publish failed: {error})", self.status);
        }
    }

    fn generate_recovery_vault(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            self.status = "sign in first".to_string();
            cx.notify();
            return;
        };
        self.ensure_device_registered(&session.access_token);
        let keys = match DeviceKeyPair::load_from_keyring() {
            Ok(Some(keys)) => keys,
            Ok(None) => {
                self.status = "device keys are not available yet".to_string();
                cx.notify();
                return;
            }
            Err(error) => {
                self.status = format!("device keys unavailable: {error}");
                cx.notify();
                return;
            }
        };
        let phrase = crate::crypto_vault::generate_recovery_phrase();
        let ciphertext = match crate::crypto_vault::encrypt_vault(&phrase, &keys) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match crate::auth_api::set_recovery_vault(
            &self.server_url,
            &session.access_token,
            &ciphertext,
        ) {
            Ok(()) => {
                self.recovery_phrase = Some(phrase);
                self.status = "Recovery phrase generated - write it down now".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn restore_device_keys(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            self.status = "sign in first".to_string();
            cx.notify();
            return;
        };
        let phrase = self
            .recovery_input
            .read_with(cx, |input, _| input.content().to_string());

        let ciphertext =
            match crate::auth_api::get_recovery_vault(&self.server_url, &session.access_token) {
                Ok(Some(ciphertext)) => ciphertext,
                Ok(None) => {
                    self.status = "no recovery vault exists for this account".to_string();
                    cx.notify();
                    return;
                }
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };

        let keys = match crate::crypto_vault::decrypt_vault(&phrase, &ciphertext) {
            Ok(keys) => keys,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        if let Err(error) = keys.save_to_keyring() {
            self.status = format!("device key storage failed: {error}");
            cx.notify();
            return;
        }

        let request = RegisterDeviceRequest {
            name: format!("{} desktop", std::env::consts::OS),
            signing_public_key: keys.signing_public_key().to_string(),
            encryption_public_key: keys.encryption_public_key().to_string(),
        };
        match crate::auth_api::register_device(&self.server_url, &session.access_token, &request) {
            Ok(summary) => self.attach_device_id(summary.id),
            Err(error) => {
                self.status = format!("device registration failed: {error}");
                cx.notify();
                return;
            }
        }

        self.recovery_input.update(cx, |input, _| input.clear());
        self.device_keys_missing = false;
        self.status = "Device keys restored".to_string();
        cx.notify();
    }

    fn attach_device_id(&mut self, device_id: String) {
        let updated = self.session.as_mut().map(|session| {
            session.device_id = Some(device_id);
            session.clone()
        });
        if let Some(session) = updated {
            let _ = self.store.save(&session);
        }
    }

    fn refresh_devices(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            self.status = "sign in first".to_string();
            cx.notify();
            return;
        };
        match crate::auth_api::list_devices(&self.server_url, &session.access_token) {
            Ok(devices) => {
                self.show_devices = true;
                self.status = format!("{} device(s)", devices.len());
                self.devices = devices;
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn revoke_device_by_id(&mut self, device_id: String, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            self.status = "sign in first".to_string();
            cx.notify();
            return;
        };
        match crate::auth_api::revoke_device(&self.server_url, &session.access_token, &device_id) {
            Ok(()) => {
                if session.device_id.as_deref() == Some(device_id.as_str()) {
                    self.sign_out(cx);
                    return;
                }
                match crate::auth_api::list_devices(&self.server_url, &session.access_token) {
                    Ok(devices) => self.devices = devices,
                    Err(error) => self.status = error,
                }
                self.status = "Device revoked".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn upload_avatar(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let path = self
            .avatar_path_input
            .read_with(cx, |input, _| input.content().to_string());
        let path = path.trim().to_string();
        if path.is_empty() {
            self.status = "enter an avatar file path first".to_string();
            cx.notify();
            return;
        }
        let outcome = (|| -> Result<String, String> {
            let bytes = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
            if bytes.len() > 2_000_000 {
                return Err("avatar file is larger than 2 MB".to_string());
            }
            let filename = std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "avatar.png".to_string());
            let content_type = crate::home_screen::guess_content_type(&path).to_string();
            let presigned = auth_api::presign_avatar(
                &self.server_url,
                &session.access_token,
                &filename,
                &content_type,
                bytes.len() as i64,
            )?;
            auth_api::upload_presigned(&presigned.upload_url, &content_type, &bytes)?;
            Ok(presigned.file_id)
        })();
        match outcome {
            Ok(file_id) => {
                match auth_api::complete_avatar(&self.server_url, &session.access_token, &file_id) {
                    Ok(user) => {
                        self.user = Some(user.clone());
                        if let Some(stored) = &mut self.session {
                            stored.user = user;
                            let stored = stored.clone();
                            let _ = self.store.save(&stored);
                        }
                        if let Some(home) = self.home.clone() {
                            let user_id = session.user.id.clone();
                            home.update(cx, |home_screen, _| {
                                home_screen.set_avatar_file(user_id, file_id);
                            });
                        }
                        self.status = "Avatar updated".to_string();
                    }
                    Err(error) => self.status = error,
                }
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn save_status(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let text = self
            .status_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::set_status(&self.server_url, &session.access_token, &text) {
            Ok(response) => {
                self.status = "Status updated".to_string();
                if let Some(home) = self.home.clone() {
                    let user_id = session.user.id.clone();
                    let status_text = response.status_text;
                    home.update(cx, |home_screen, _| {
                        home_screen.set_user_status(user_id, status_text);
                    });
                }
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn save_profile_name(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let name = self
            .profile_name_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::update_profile(&self.server_url, &session.access_token, &name) {
            Ok(user) => {
                self.user = Some(user.clone());
                if let Some(stored) = &mut self.session {
                    stored.user = user;
                    let stored = stored.clone();
                    let _ = self.store.save(&stored);
                }
                self.status = "Profile updated".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &self.session {
            let _ = auth_api::logout(&self.server_url, &session.refresh_token);
        }
        let _ = self.store.clear();
        self.recovery_input.update(cx, |input, _| input.clear());
        self.session = None;
        self.user = None;
        self.recovery_phrase = None;
        self.devices.clear();
        self.show_devices = false;
        if let Some(home) = self.home.clone() {
            home.update(cx, |home_screen, _| home_screen.stop_realtime());
        }
        self.home = None;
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
                let expires_at_ms = Some(crate::home_screen::token_expiry_ms(
                    crate::home_screen::now_ms(),
                    response.expires_in,
                ));
                let stored = StoredSession {
                    access_token: response.access_token,
                    refresh_token: response.refresh_token,
                    expires_at_ms,
                    device_id: None,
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
        .child(
            div()
                .text_sm()
                .text_color(rgba(crate::theme::TEXT_SECONDARY))
                .child(label),
        )
        .child(input)
}

fn is_auth_submit_enter(key: &str, shift: bool) -> bool {
    !shift && key.eq_ignore_ascii_case("enter")
}

fn status_color(status: &str) -> u32 {
    let lowered = status.to_lowercase();
    if lowered.contains("error")
        || lowered.contains("fail")
        || lowered.contains("invalid")
        || lowered.contains("unreachable")
        || lowered.contains("required")
        || lowered.contains("denied")
    {
        crate::theme::DANGER
    } else if lowered.contains("ok") || lowered.contains("created") || lowered.contains("signed") {
        crate::theme::SUCCESS
    } else {
        crate::theme::TEXT_SECONDARY
    }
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
            .bg(rgba(crate::theme::BG_APP))
            .text_color(rgba(crate::theme::TEXT))
            .on_key_down(
                cx.listener(|screen, event: &gpui::KeyDownEvent, window, cx| {
                    if screen.user.is_some() {
                        return;
                    }
                    if !is_auth_submit_enter(&event.keystroke.key, event.keystroke.modifiers.shift)
                    {
                        return;
                    }
                    let focused = [
                        &screen.email,
                        &screen.username,
                        &screen.password,
                        &screen.confirm_password,
                    ]
                    .iter()
                    .any(|input| {
                        input.read_with(cx, |input, cx| input.focus_handle(cx).is_focused(window))
                    });
                    if focused {
                        screen.submit(cx);
                    }
                }),
            );

        if let Some(user) = &self.user {
            // Top-aligned (not centered) so the home screen below the
            // account header gets the remaining window height.
            let mut signed_in = div()
                .size_full()
                .flex()
                .flex_col()
                .gap_2()
                .pt_3()
                .bg(rgba(crate::theme::BG_APP))
                .text_color(rgba(crate::theme::TEXT))
                .child(
                    div()
                        .w_full()
                        .px_4()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child("discord"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .text_color(rgba(crate::theme::TEXT_SECONDARY))
                                .child(format!(
                                    "Signed in as {} \u{00b7} {}",
                                    user.display_name, self.status
                                )),
                        )
                        .child(
                            div()
                                .id("toggle-profile-settings")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(|screen, _, _, cx| {
                                    screen.show_profile_settings = !screen.show_profile_settings;
                                    cx.notify();
                                }))
                                .child("Profile"),
                        )
                        .child(
                            div()
                                .id("toggle-notifications")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(|screen, _, _, cx| {
                                    screen.notifications_mode = screen.notifications_mode.next();
                                    crate::client_notifications::save_notifications_mode(
                                        screen.notifications_mode,
                                    );
                                    if let Some(home) = screen.home.clone() {
                                        let mode = screen.notifications_mode;
                                        home.update(cx, |home_screen, _| {
                                            home_screen.set_notifications_mode(mode);
                                        });
                                    }
                                    cx.notify();
                                }))
                                .child(self.notifications_mode.label()),
                        )
                        .child(
                            div()
                                .id("devices")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(0xffffff22))
                                .on_click(
                                    cx.listener(|screen, _, _, cx| screen.refresh_devices(cx)),
                                )
                                .child("Devices"),
                        )
                        .child(
                            div()
                                .id("sign-out")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(0x5865f2ff))
                                .on_click(cx.listener(|screen, _, _, cx| screen.sign_out(cx)))
                                .child("Sign out"),
                        ),
                );
            if self.show_profile_settings {
                signed_in = signed_in.child(
                    div()
                        .mx_4()
                        .mb_2()
                        .p_3()
                        .rounded_lg()
                        .bg(rgba(crate::theme::BG_PANEL))
                        .border_1()
                        .border_color(rgba(crate::theme::BORDER))
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_end()
                        .gap_3()
                        .child(field("Display name", self.profile_name_input.clone()))
                        .child(
                            div()
                                .id("save-profile")
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(
                                    cx.listener(|screen, _, _, cx| screen.save_profile_name(cx)),
                                )
                                .child("Save profile"),
                        )
                        .child(field("Status", self.status_input.clone()))
                        .child(
                            div()
                                .id("save-status")
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(|screen, _, _, cx| screen.save_status(cx)))
                                .child("Save status"),
                        )
                        .child(field("Avatar file path", self.avatar_path_input.clone()))
                        .child(
                            div()
                                .id("upload-avatar")
                                .px_4()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(|screen, _, _, cx| screen.upload_avatar(cx)))
                                .child("Upload avatar"),
                        ),
                );
            }

            if self.show_devices {
                for device in &self.devices {
                    let key_prefix: String = device.signing_public_key.chars().take(8).collect();
                    let state = if device.revoked { "revoked" } else { "active" };
                    let mut row = div()
                        .w_80()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().child(device.name.clone()))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgba(0xa6adc8ff))
                                .child(key_prefix),
                        )
                        .child(div().text_sm().text_color(rgba(0xa6adc8ff)).child(state));
                    if !device.revoked {
                        let revoke_id = device.id.clone();
                        row = row.child(
                            div()
                                .id(revoke_id.clone())
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(0xff5555ff))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    screen.revoke_device_by_id(revoke_id.clone(), cx)
                                }))
                                .child("Revoke"),
                        );
                    }
                    signed_in = signed_in.child(row);
                }
            }

            if self.home.is_none() {
                if let Some(session) = self.session.clone() {
                    let server_url = self.server_url.clone();
                    let user_id = session.user.id.clone();
                    let device_id = session.device_id.clone().unwrap_or_default();
                    let notifications_mode = self.notifications_mode;
                    let refresh_token = session.refresh_token.clone();
                    let expires_at_ms = session.expires_at_ms;
                    let user = session.user.clone();
                    self.home = Some(cx.new(|cx| {
                        let mut home = crate::home_screen::HomeScreen::new(
                            cx,
                            server_url,
                            session.access_token,
                            user_id,
                            device_id,
                        );
                        home.set_session_refresh(refresh_token, expires_at_ms, user);
                        home.set_notifications_mode(notifications_mode);
                        home
                    }));
                }
            }
            if let Some(home) = self.home.clone() {
                signed_in = signed_in.child(div().flex_1().w_full().min_h_0().child(home));
            }

            if self.device_keys_missing {
                return signed_in
                    .child(
                        div()
                            .w_80()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(field("Recovery phrase", self.recovery_input.clone())),
                    )
                    .child(
                        div()
                            .id("restore-device-keys")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0x5865f2ff))
                            .on_click(
                                cx.listener(|screen, _, _, cx| screen.restore_device_keys(cx)),
                            )
                            .child("Restore device keys"),
                    )
                    .into_any_element();
            }

            let signed_in = signed_in.child(
                div()
                    .id("generate-recovery-phrase")
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| screen.generate_recovery_vault(cx)))
                    .child("Generate recovery phrase"),
            );

            return match &self.recovery_phrase {
                Some(phrase) => signed_in
                    .child(div().w_80().text_sm().text_color(rgba(0xffcc66ff)).child(
                        "Write this phrase down now. Anyone with it can restore your device keys:",
                    ))
                    .child(div().w_80().child(phrase.clone()))
                    .into_any_element(),
                None => signed_in.into_any_element(),
            };
        }

        let mut form = div()
            .w(px(400.0))
            .flex()
            .flex_col()
            .gap_4()
            .bg(rgba(crate::theme::BG_PANEL))
            .border_1()
            .border_color(rgba(crate::theme::BORDER_STRONG))
            .rounded_xl()
            .px_8()
            .py_8()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(div().text_2xl().child("discord"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgba(crate::theme::TEXT_SECONDARY))
                            .child("Self-hosted community chat"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("sign-in-tab")
                            .flex_1()
                            .text_center()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if self.mode == AuthMode::SignIn {
                                rgba(0x5865f2ff)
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
                            .flex_1()
                            .text_center()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if self.mode == AuthMode::SignUp {
                                rgba(0x5865f2ff)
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
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field("Email", self.email.clone())),
            );

        if self.mode == AuthMode::SignUp {
            form = form.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field("Username", self.username.clone())),
            );
        }

        form = form.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_3()
                .child(field("Password", self.password.clone())),
        );

        if self.mode == AuthMode::SignUp {
            form = form.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field("Confirm password", self.confirm_password.clone())),
            );
        }

        root.child(
            form.child(
                div()
                    .id("submit-auth")
                    .w_full()
                    .py_3()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::ACCENT))
                    .text_center()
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
                    .text_center()
                    .text_color(rgba(status_color(&self.status)))
                    .child(self.status.clone()),
            ),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::is_auth_submit_enter;

    #[test]
    fn auth_submit_enter_rules() {
        assert!(is_auth_submit_enter("enter", false));
        assert!(is_auth_submit_enter("Enter", false));
        assert!(!is_auth_submit_enter("enter", true));
        assert!(!is_auth_submit_enter("k", false));
    }
}
