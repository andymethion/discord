use crate::auth_api;
use crate::text_input::TextInput;
use discord_core::messages::MessageSummary;
use discord_core::servers::{ChannelSummary, ServerSummary};
use gpui::{
    div, rgba, uniform_list, AppContext, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};

pub struct HomeScreen {
    server_url: String,
    access_token: String,
    current_user_id: String,
    servers: Vec<ServerSummary>,
    selected_server_id: Option<String>,
    channels: Vec<ChannelSummary>,
    selected_channel_id: Option<String>,
    messages: Vec<MessageSummary>,
    show_new_server: bool,
    encrypted: bool,
    name_input: Entity<TextInput>,
    show_join: bool,
    join_code_input: Entity<TextInput>,
    show_new_channel: bool,
    new_channel_name: Entity<TextInput>,
    composer_input: Entity<TextInput>,
    editing_message_id: Option<String>,
    edit_input: Entity<TextInput>,
    invite_code: Option<String>,
    realtime_key: Option<String>,
    realtime_stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    realtime_outbound: Option<tokio::sync::mpsc::Sender<String>>,
    online_users: std::collections::HashSet<String>,
    last_typing_sent_ms: Option<i64>,
    last_composer_snapshot: String,
    status: String,
}

impl HomeScreen {
    pub fn new(
        cx: &mut Context<Self>,
        server_url: String,
        access_token: String,
        current_user_id: String,
    ) -> Self {
        let mut screen = Self {
            server_url,
            access_token,
            current_user_id,
            servers: Vec::new(),
            selected_server_id: None,
            channels: Vec::new(),
            selected_channel_id: None,
            messages: Vec::new(),
            show_new_server: false,
            encrypted: true,
            name_input: cx.new(|cx| TextInput::new(cx, "Server name")),
            show_join: false,
            join_code_input: cx.new(|cx| TextInput::new(cx, "Invite code")),
            show_new_channel: false,
            new_channel_name: cx.new(|cx| TextInput::new(cx, "Channel name")),
            composer_input: cx.new(|cx| TextInput::new(cx, "Message")),
            editing_message_id: None,
            edit_input: cx.new(|cx| TextInput::new(cx, "Edit message")),
            invite_code: None,
            realtime_key: None,
            realtime_stop: None,
            realtime_outbound: None,
            online_users: std::collections::HashSet::new(),
            last_typing_sent_ms: None,
            last_composer_snapshot: String::new(),
            status: "Loading servers...".to_string(),
        };
        screen.refresh_servers();
        screen
    }

    fn refresh_servers(&mut self) {
        match auth_api::list_servers(&self.server_url, &self.access_token) {
            Ok(servers) => {
                self.servers = servers;
                let selected_exists = self
                    .selected_server_id
                    .as_ref()
                    .is_some_and(|id| self.servers.iter().any(|server| &server.id == id));
                if !selected_exists {
                    self.selected_server_id = self.servers.first().map(|server| server.id.clone());
                    self.selected_channel_id = None;
                    self.load_channels();
                }
                if self.selected_server_id.is_none() {
                    self.status = "No servers yet".to_string();
                }
            }
            Err(error) => self.status = error,
        }
    }

    fn load_channels(&mut self) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.channels.clear();
            return;
        };
        match auth_api::list_channels(&self.server_url, &self.access_token, &server_id) {
            Ok(channels) => {
                let channel_still_selected = self
                    .selected_channel_id
                    .as_ref()
                    .is_some_and(|id| channels.iter().any(|channel| &channel.id == id));
                if !channel_still_selected {
                    self.selected_channel_id = None;
                }
                self.status = format!("{} channel(s)", channels.len());
                self.channels = channels;
            }
            Err(error) => self.status = error,
        }
    }

    fn select_server(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.selected_server_id = Some(server_id);
        self.selected_channel_id = None;
        self.messages.clear();
        self.stop_realtime();
        self.channels.clear();
        self.load_channels();
        cx.notify();
    }

    fn select_channel(&mut self, channel_id: String, cx: &mut Context<Self>) {
        self.selected_channel_id = Some(channel_id);
        self.load_messages();
        self.start_realtime_listener(cx);
        cx.notify();
    }

    pub fn stop_realtime(&mut self) {
        if let Some(stop) = &self.realtime_stop {
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        self.realtime_stop = None;
        self.realtime_outbound = None;
        self.realtime_key = None;
    }

    fn start_realtime_listener(&mut self, cx: &mut Context<Self>) {
        let Some(channel_id) = self.selected_channel_id.clone() else {
            return;
        };
        if self.realtime_key.as_deref() == Some(channel_id.as_str()) {
            return;
        }
        self.stop_realtime();

        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (receiver, outbound, _handle) = crate::realtime_client::spawn_listener(
            self.server_url.clone(),
            self.access_token.clone(),
            vec![channel_id.clone()],
            stop.clone(),
        );
        self.realtime_stop = Some(stop);
        self.realtime_outbound = Some(outbound);
        self.realtime_key = Some(channel_id);

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(100))
                .await;
            let mut events = Vec::new();
            while let Ok(event) = receiver.try_recv() {
                events.push(event);
            }
            let updated = this.update(cx, |screen, cx| {
                let mut changed = !events.is_empty();
                for event in events {
                    screen.apply_realtime_event(event);
                }
                if screen.maybe_send_typing(cx) {
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            });
            if updated.is_err() {
                break;
            }
        })
        .detach();
    }

    fn maybe_send_typing(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(channel_id) = self.selected_channel_id.clone() else {
            return false;
        };
        let Some(outbound) = &self.realtime_outbound else {
            return false;
        };
        let content = self
            .composer_input
            .read_with(cx, |input, _| input.content().to_string());
        if content.trim().is_empty() || content == self.last_composer_snapshot {
            self.last_composer_snapshot = content;
            return false;
        }
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        if !typing_due(self.last_typing_sent_ms, now_ms) {
            return false;
        }
        let event =
            discord_core::realtime::RealtimeEvent::typing_start(&channel_id, &self.current_user_id);
        if let Ok(text) = serde_json::to_string(&event) {
            let _ = outbound.try_send(text);
        }
        self.last_typing_sent_ms = Some(now_ms);
        self.last_composer_snapshot = content;
        true
    }

    fn apply_realtime_event(&mut self, event: discord_core::realtime::RealtimeEvent) {
        match event.event_type.as_str() {
            "presence.online" => {
                if let Some(author) = &event.author_id {
                    self.online_users.insert(author.clone());
                }
                return;
            }
            "presence.offline" => {
                if let Some(author) = &event.author_id {
                    self.online_users.remove(author);
                }
                return;
            }
            _ => {}
        }
        if self.selected_channel_id.as_deref() != Some(event.channel_id.as_str()) {
            return;
        }
        match event.event_type.as_str() {
            "message.created" => {
                if let Some(message) = event.message {
                    if self
                        .messages
                        .iter()
                        .all(|existing| existing.id != message.id)
                    {
                        self.messages.insert(0, message);
                    }
                }
            }
            "message.updated" => {
                if let Some(updated) = event.message {
                    if let Some(existing) = self
                        .messages
                        .iter_mut()
                        .find(|message| message.id == updated.id)
                    {
                        *existing = updated;
                    }
                }
            }
            "message.deleted" => {
                if let Some(deleted) = event.message {
                    self.messages.retain(|message| message.id != deleted.id);
                }
            }
            "typing.start" => {
                let author: String = event
                    .author_id
                    .as_deref()
                    .unwrap_or_default()
                    .chars()
                    .take(8)
                    .collect();
                self.status = format!("{author} is typing...");
            }
            _ => {}
        }
    }

    fn load_messages(&mut self) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.messages.clear();
            return;
        };
        match auth_api::list_messages(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            50,
            None,
        ) {
            Ok(messages) => {
                self.status = format!("{} message(s)", messages.len());
                self.messages = messages;
            }
            Err(error) => {
                self.messages.clear();
                self.status = error;
            }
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
                self.selected_server_id = Some(created.id);
                self.name_input.update(cx, |input, _| input.clear());
                self.show_new_server = false;
                self.refresh_servers();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn join_server(&mut self, cx: &mut Context<Self>) {
        let code = self
            .join_code_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::join_server(&self.server_url, &self.access_token, &code) {
            Ok(joined) => {
                self.status = format!("Joined {}", joined.name);
                self.selected_server_id = Some(joined.id);
                self.join_code_input.update(cx, |input, _| input.clear());
                self.show_join = false;
                self.refresh_servers();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn send_current_message(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let body = self
            .composer_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::send_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &body,
        ) {
            Ok(sent) => {
                self.messages.insert(0, sent);
                self.composer_input.update(cx, |input, _| input.clear());
                self.status = "Message sent".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn start_edit(&mut self, message_id: String, body: String, cx: &mut Context<Self>) {
        self.editing_message_id = Some(message_id);
        self.edit_input
            .update(cx, |input, _| input.set_content(&body));
        cx.notify();
    }

    fn save_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id), Some(message_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
            self.editing_message_id.clone(),
        ) else {
            return;
        };
        let body = self
            .edit_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::edit_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &message_id,
            &body,
        ) {
            Ok(edited) => {
                if let Some(existing) = self
                    .messages
                    .iter_mut()
                    .find(|message| message.id == edited.id)
                {
                    *existing = edited;
                }
                self.editing_message_id = None;
                self.status = "Message edited".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_current_message(&mut self, message_id: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        match auth_api::delete_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &message_id,
        ) {
            Ok(()) => {
                self.messages.retain(|message| message.id != message_id);
                if self.editing_message_id.as_deref() == Some(message_id.as_str()) {
                    self.editing_message_id = None;
                }
                self.status = "Message deleted".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        self.editing_message_id = None;
        self.edit_input.update(cx, |input, _| input.clear());
        cx.notify();
    }

    fn create_channel(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .new_channel_name
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::create_channel(&self.server_url, &self.access_token, &server_id, &name) {
            Ok(created) => {
                self.new_channel_name.update(cx, |input, _| input.clear());
                self.show_new_channel = false;
                self.load_channels();
                self.status = format!("Created #{}", created.name);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn create_invite(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        match auth_api::create_invite(&self.server_url, &self.access_token, &server_id, None, None)
        {
            Ok(invite) => {
                self.status = "Invite created".to_string();
                self.invite_code = Some(invite.code);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }
}

fn typing_due(last_sent_ms: Option<i64>, now_ms: i64) -> bool {
    last_sent_ms.is_none_or(|last| now_ms - last >= 3_000)
}

fn format_time_ms(created_at_ms: i64) -> String {
    let total_seconds = created_at_ms.div_euclid(1000);
    let hours = (total_seconds / 3600).rem_euclid(24);
    let minutes = (total_seconds / 60).rem_euclid(60);
    format!("{hours:02}:{minutes:02}")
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
            let server_id = server.id.clone();
            let selected = self.selected_server_id.as_deref() == Some(server.id.as_str());
            server_list = server_list.child(
                div()
                    .id(server.id.clone())
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if selected {
                        rgba(0x5865f2)
                    } else {
                        rgba(0xffffff22)
                    })
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.select_server(server_id.clone(), cx)
                    }))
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
            )
            .child(
                div()
                    .id("join-server-toggle")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.show_join = !screen.show_join;
                        cx.notify();
                    }))
                    .child("Join with code"),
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

        if self.show_join {
            sidebar = sidebar
                .child(labelled_field("Invite code", self.join_code_input.clone()))
                .child(
                    div()
                        .id("join-server")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0x5865f2))
                        .on_click(cx.listener(|screen, _, _, cx| screen.join_server(cx)))
                        .child("Join server"),
                );
        }

        let selected_server_name = self
            .selected_server_id
            .as_ref()
            .and_then(|id| self.servers.iter().find(|server| &server.id == id))
            .map(|server| server.name.clone());

        let mut channel_list = div().flex().flex_col().gap_1();
        for channel in &self.channels {
            let channel_id = channel.id.clone();
            let selected = self.selected_channel_id.as_deref() == Some(channel.id.as_str());
            channel_list = channel_list.child(
                div()
                    .id(channel.id.clone())
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if selected {
                        rgba(0x5865f2)
                    } else {
                        rgba(0xffffff11)
                    })
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.select_channel(channel_id.clone(), cx)
                    }))
                    .child(format!("# {}", channel.name)),
            );
        }

        let mut channel_column = div()
            .w_64()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .border_r_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .text_xl()
                    .child(selected_server_name.unwrap_or_else(|| "Channels".to_string())),
            )
            .child(channel_list);

        if self.selected_server_id.is_some() {
            channel_column = channel_column.child(
                div()
                    .id("new-channel-toggle")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0x5865f2))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.show_new_channel = !screen.show_new_channel;
                        cx.notify();
                    }))
                    .child("New channel"),
            );
            if self.show_new_channel {
                channel_column = channel_column
                    .child(labelled_field("Name", self.new_channel_name.clone()))
                    .child(
                        div()
                            .id("create-channel")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0x5865f2))
                            .on_click(cx.listener(|screen, _, _, cx| screen.create_channel(cx)))
                            .child("Create channel"),
                    );
            }
            channel_column = channel_column.child(
                div()
                    .id("create-invite")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| screen.create_invite(cx)))
                    .child("Create invite"),
            );
            if let Some(code) = &self.invite_code {
                channel_column = channel_column.child(
                    div()
                        .text_sm()
                        .text_color(rgba(0xffcc66))
                        .child(code.clone()),
                );
            }
        }

        let selected_channel_name = self
            .selected_channel_id
            .as_ref()
            .and_then(|id| self.channels.iter().find(|channel| &channel.id == id))
            .map(|channel| channel.name.clone());

        div()
            .size_full()
            .flex()
            .flex_row()
            .child(sidebar)
            .child(channel_column)
            .child(match &selected_channel_name {
                Some(name) => {
                    let name = name.clone();
                    div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .w_full()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(rgba(0xffffff22))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_xl().child(format!("#{name}")))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgba(0xa6adc8))
                                        .child(format!("{} online", self.online_users.len())),
                                ),
                        )
                        .child(div().flex_1().child(if self.messages.is_empty() {
                            div()
                                .px_4()
                                .py_3()
                                .text_color(rgba(0xa6adc8))
                                .child("No messages yet")
                                .into_any_element()
                        } else {
                            uniform_list(
                                "messages",
                                self.messages.len(),
                                cx.processor(|screen, range, _window, cx| {
                                    let mut items = Vec::new();
                                    for ix in range {
                                        let Some(message): Option<&MessageSummary> =
                                            screen.messages.get(screen.messages.len() - 1 - ix)
                                        else {
                                            continue;
                                        };
                                        let author_prefix: String =
                                            message.author_id.chars().take(8).collect();
                                        let mut item = div()
                                            .px_4()
                                            .py_1()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div().text_sm().text_color(rgba(0xa6adc8)).child(
                                                    format!(
                                                        "{} · {}",
                                                        author_prefix,
                                                        format_time_ms(message.created_at_ms)
                                                    ),
                                                ),
                                            )
                                            .child(div().child(message.body.clone()));

                                        if screen.editing_message_id.as_deref()
                                            == Some(message.id.as_str())
                                        {
                                            item = item.child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .child(screen.edit_input.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("save-edit")
                                                            .px_3()
                                                            .py_1()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0x5865f2))
                                                            .on_click(cx.listener(
                                                                |screen, _, _, cx| {
                                                                    screen.save_edit(cx)
                                                                },
                                                            ))
                                                            .child("Save"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("cancel-edit")
                                                            .px_3()
                                                            .py_1()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff22))
                                                            .on_click(cx.listener(
                                                                |screen, _, _, cx| {
                                                                    screen.cancel_edit(cx)
                                                                },
                                                            ))
                                                            .child("Cancel"),
                                                    ),
                                            );
                                        } else if message.author_id == screen.current_user_id {
                                            let message_id = message.id.clone();
                                            let body = message.body.clone();
                                            let delete_id = message.id.clone();
                                            item = item.child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .id(format!("edit-{}", message.id))
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff22))
                                                            .on_click(cx.listener(
                                                                move |screen, _, _, cx| {
                                                                    screen.start_edit(
                                                                        message_id.clone(),
                                                                        body.clone(),
                                                                        cx,
                                                                    )
                                                                },
                                                            ))
                                                            .child("Edit"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(format!("delete-{}", message.id))
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xff5555))
                                                            .on_click(cx.listener(
                                                                move |screen, _, _, cx| {
                                                                    screen.delete_current_message(
                                                                        delete_id.clone(),
                                                                        cx,
                                                                    )
                                                                },
                                                            ))
                                                            .child("Delete"),
                                                    ),
                                            );
                                        }
                                        items.push(item);
                                    }
                                    items
                                }),
                            )
                            .h_full()
                            .into_any_element()
                        }))
                        .child(
                            div()
                                .w_full()
                                .px_4()
                                .py_3()
                                .border_t_1()
                                .border_color(rgba(0xffffff22))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().child(self.composer_input.clone()))
                                .child(
                                    div()
                                        .id("send-message")
                                        .px_4()
                                        .py_2()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(rgba(0x5865f2))
                                        .on_click(cx.listener(|screen, _, _, cx| {
                                            screen.send_current_message(cx)
                                        }))
                                        .child("Send"),
                                ),
                        )
                }
                None => div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(div().text_xl().child("discord"))
                    .child(div().text_color(rgba(0xa6adc8)).child("Select a channel"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgba(0xa6adc8))
                            .child(self.status.clone()),
                    ),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{format_time_ms, typing_due};

    #[test]
    fn typing_is_throttled_to_three_seconds() {
        assert!(typing_due(None, 1_000));
        assert!(!typing_due(Some(1_000), 3_999));
        assert!(typing_due(Some(1_000), 4_000));
    }

    #[test]
    fn formats_utc_clock_time() {
        assert_eq!(format_time_ms(0), "00:00");
        assert_eq!(format_time_ms(3_723_000), "01:02");
        assert_eq!(format_time_ms(86_340_000), "23:59");
    }
}
