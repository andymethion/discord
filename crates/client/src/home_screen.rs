use crate::auth_api;
use crate::text_input::TextInput;
use base64::{engine::general_purpose::STANDARD, Engine};
use discord_core::auth::{DeviceSummary, UserSummary};
use discord_core::conversations::{DirectConversationListItem, DirectMessageSummary};
use discord_core::groups::{GroupMessageSummary, GroupSummary};
use discord_core::messages::{MessageSummary, PollOptionSummary, PollSummary, SavedMessageSummary};
use discord_core::servers::{
    ChannelSummary, InviteListSummary, MemberSummary, PinnedMessageSummary, ServerSummary,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, rgba, uniform_list, AppContext, Context, Entity, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HomeMode {
    #[default]
    Servers,
    Direct,
    Groups,
}

pub struct HomeScreen {
    server_url: String,
    access_token: String,
    refresh_token: Option<String>,
    access_token_expires_at_ms: Option<i64>,
    current_user_summary: Option<UserSummary>,
    current_user_id: String,
    current_device_id: String,
    servers: Vec<ServerSummary>,
    selected_server_id: Option<String>,
    channels: Vec<ChannelSummary>,
    server_members: Vec<MemberSummary>,
    channel_members: Vec<MemberSummary>,
    audit_entries: Vec<discord_core::servers::AuditEntrySummary>,
    ban_entries: Vec<discord_core::servers::BanEntrySummary>,
    categories: Vec<discord_core::servers::CategorySummary>,
    collapsed_categories: std::collections::HashSet<String>,
    roles: Vec<discord_core::servers::RoleSummary>,
    threads: Vec<ChannelSummary>,
    thread_title_input: Entity<TextInput>,
    role_name_input: Entity<TextInput>,
    role_color_input: Entity<TextInput>,
    role_id_input: Entity<TextInput>,
    show_new_category: bool,
    show_new_thread: bool,
    show_search: bool,
    show_server_menu: bool,
    show_plus_menu: bool,
    private_channel: bool,
    forum_channel: bool,
    forum_tag_input: Entity<TextInput>,
    forum_tag_id_input: Entity<TextInput>,
    forum_topics: Vec<discord_core::servers::ForumTopicSummary>,
    server_search_input: Entity<TextInput>,
    message_search_results: Vec<discord_core::search::SearchHitSummary>,
    voice_participants: Vec<discord_core::voice::VoiceParticipantSummary>,
    voice_counts: std::collections::HashMap<String, i64>,
    voice_participants_by_channel:
        std::collections::HashMap<String, Vec<discord_core::voice::VoiceParticipantSummary>>,
    joined_voice_channel_id: Option<String>,
    active_call_kind: Option<String>,
    voice_client: Option<crate::voice_client::VoiceClient>,
    voice_camera_on: bool,
    voice_mic_on: bool,
    voice_camera_published: bool,
    voice_camera_capture_stopped: bool,
    voice_speaking_snapshot: std::collections::HashSet<String>,
    voice_frame_snapshot: std::collections::HashMap<String, usize>,
    voice_screen_published: bool,
    voice_screen_capture_stopped: bool,
    show_server_tools: bool,
    server_settings_tab: usize,
    show_emoji_picker: bool,
    history_exhausted: bool,
    auto_load_armed: bool,
    attach_path_input: Entity<TextInput>,
    server_name_input: Entity<TextInput>,
    rename_channel_input: Entity<TextInput>,
    channel_topic_input: Entity<TextInput>,
    slowmode_input: Entity<TextInput>,
    rename_category_input: Entity<TextInput>,
    rename_role_input: Entity<TextInput>,
    server_icon_path_input: Entity<TextInput>,
    show_new_group: bool,
    show_new_dm: bool,
    show_friends: bool,
    show_inbox: bool,
    muted_channels: std::collections::HashSet<String>,
    friend_requests_incoming: Vec<discord_core::auth::FriendRequestSummary>,
    friend_requests_outgoing: Vec<discord_core::auth::FriendRequestSummary>,
    friends_list: Vec<UserSummary>,
    show_nitro: bool,
    show_shop: bool,
    friends_tab: u8,
    show_add_friend: bool,
    friends_search_input: Entity<TextInput>,
    show_group_manage: bool,
    voice_screen_on: bool,
    channel_member_input: Entity<TextInput>,
    new_category_name: Entity<TextInput>,
    selected_channel_id: Option<String>,
    channel_mls_id: Option<String>,
    encrypted_messages: Vec<discord_core::servers::EncryptedChannelMessageSummary>,
    encrypted_plaintext: std::collections::HashMap<String, String>,
    messages: Vec<MessageSummary>,
    messages_scroll: gpui::UniformListScrollHandle,
    encrypted_messages_scroll: gpui::UniformListScrollHandle,
    direct_messages_scroll: gpui::UniformListScrollHandle,
    group_messages_scroll: gpui::UniformListScrollHandle,
    attachment_images: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    attachment_thumbnails: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    unread_counts: std::collections::HashMap<String, i64>,
    read_positions: std::collections::HashMap<String, i64>,
    unread_boundary_ms: Option<i64>,
    server_unread_counts: std::collections::HashMap<String, i64>,
    reactions_by_message:
        std::collections::HashMap<String, Vec<discord_core::reactions::ReactionSummary>>,
    replying_to_id: Option<String>,
    replying_to_preview: String,
    show_new_server: bool,
    encrypted: bool,
    name_input: Entity<TextInput>,
    show_join: bool,
    join_code_input: Entity<TextInput>,
    show_new_channel: bool,
    new_channel_category_id: Option<String>,
    new_channel_name: Entity<TextInput>,
    create_slowmode_input: Entity<TextInput>,
    composer_input: Entity<TextInput>,
    editing_message_id: Option<String>,
    edit_input: Entity<TextInput>,
    invite_code: Option<String>,
    invites: Vec<InviteListSummary>,
    webhooks: Vec<discord_core::messages::WebhookSummary>,
    webhook_name_input: Entity<TextInput>,
    webhook_token: Option<String>,
    mode: HomeMode,
    direct_conversations: Vec<DirectConversationListItem>,
    selected_conversation_id: Option<String>,
    selected_peer: Option<UserSummary>,
    peer_devices: Vec<DeviceSummary>,
    search_input: Entity<TextInput>,
    search_results: Vec<UserSummary>,
    direct_messages: Vec<DirectMessageSummary>,
    direct_plaintext: std::collections::HashMap<String, String>,
    direct_group_id: Option<String>,
    dm_composer: Entity<TextInput>,
    composer_drafts: std::collections::HashMap<String, String>,
    pending_welcome_count: usize,
    groups: Vec<GroupSummary>,
    selected_group_id: Option<String>,
    group_members: Vec<MemberSummary>,
    group_messages: Vec<GroupMessageSummary>,
    group_plaintext: std::collections::HashMap<String, String>,
    group_mls_id: Option<String>,
    group_composer: Entity<TextInput>,
    group_name_input: Entity<TextInput>,
    rename_group_input: Entity<TextInput>,
    group_members_input: Entity<TextInput>,
    group_new_member_input: Entity<TextInput>,
    pending_group_count: usize,
    realtime_key: Option<String>,
    realtime_stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    realtime_outbound: Option<tokio::sync::mpsc::Sender<String>>,
    online_users: std::collections::HashSet<String>,
    last_typing_sent_ms: Option<i64>,
    typing_authors: std::collections::HashMap<String, i64>,
    pinned_messages: Vec<PinnedMessageSummary>,
    polls_by_message: std::collections::HashMap<String, PollSummary>,
    show_poll_form: bool,
    poll_question_input: Entity<TextInput>,
    poll_duration_input: Entity<TextInput>,
    poll_option_inputs: Vec<Entity<TextInput>>,
    user_statuses: std::collections::HashMap<String, String>,
    avatar_files: std::collections::HashMap<String, String>,
    blocked_users: std::collections::HashSet<String>,
    avatar_images: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    pinned_plaintext: std::collections::HashMap<String, String>,
    show_pinned: bool,
    show_members: bool,
    show_attach_field: bool,
    saved_messages: Vec<SavedMessageSummary>,
    profile_user: Option<MemberSummary>,
    show_saved: bool,
    forwarding_message: Option<ForwardingMessage>,
    forward_channels: Vec<(String, String, bool, Vec<ChannelSummary>)>,
    hovered_message: Option<String>,
    hovered_channel: Option<String>,
    hovered_category: Option<String>,
    hovered_conversation: Option<String>,
    revealed_spoilers: std::collections::HashSet<String>,
    notifications_mode: crate::client_notifications::NotificationsMode,
    show_quick_switch: bool,
    quick_query_input: Entity<TextInput>,
    last_quick_snapshot: String,
    quick_selected: usize,
    show_shortcuts: bool,
    last_composer_snapshot: String,
    status: String,
}

impl HomeScreen {
    pub fn new(
        cx: &mut Context<Self>,
        server_url: String,
        access_token: String,
        current_user_id: String,
        current_device_id: String,
    ) -> Self {
        let mut screen = Self {
            server_url,
            access_token,
            refresh_token: None,
            access_token_expires_at_ms: None,
            current_user_summary: None,
            current_user_id,
            current_device_id,
            servers: Vec::new(),
            selected_server_id: None,
            channels: Vec::new(),
            server_members: Vec::new(),
            channel_members: Vec::new(),
            audit_entries: Vec::new(),
            ban_entries: Vec::new(),
            categories: Vec::new(),
            collapsed_categories: std::collections::HashSet::new(),
            roles: Vec::new(),
            threads: Vec::new(),
            thread_title_input: cx.new(|cx| TextInput::new(cx, "Thread title")),
            role_name_input: cx.new(|cx| TextInput::new(cx, "Role name")),
            role_color_input: cx.new(|cx| TextInput::new(cx, "Role color hex (optional)")),
            role_id_input: cx.new(|cx| TextInput::new(cx, "Role ID")),
            show_new_category: false,
            show_new_thread: false,
            show_search: false,
            show_server_menu: false,
            show_plus_menu: false,
            new_channel_category_id: None,
            private_channel: false,
            forum_channel: false,
            forum_tag_input: cx.new(|cx| TextInput::new(cx, "Tag name")),
            forum_tag_id_input: cx.new(|cx| TextInput::new(cx, "Tag ID")),
            forum_topics: Vec::new(),
            server_search_input: cx.new(|cx| TextInput::new_flat(cx, "Search")),
            message_search_results: Vec::new(),
            voice_participants: Vec::new(),
            voice_counts: std::collections::HashMap::new(),
            voice_participants_by_channel: std::collections::HashMap::new(),
            joined_voice_channel_id: None,
            active_call_kind: None,
            voice_client: None,
            voice_camera_on: false,
            voice_mic_on: true,
            voice_camera_published: false,
            voice_camera_capture_stopped: false,
            voice_speaking_snapshot: std::collections::HashSet::new(),
            voice_frame_snapshot: std::collections::HashMap::new(),
            voice_screen_published: false,
            voice_screen_capture_stopped: false,
            show_server_tools: false,
            server_settings_tab: 0,
            show_emoji_picker: false,
            history_exhausted: false,
            auto_load_armed: true,
            attach_path_input: cx.new(|cx| TextInput::new(cx, "File path to attach (optional)")),
            server_name_input: cx.new(|cx| TextInput::new(cx, "New server name")),
            rename_channel_input: cx.new(|cx| TextInput::new(cx, "New channel name")),
            channel_topic_input: cx.new(|cx| TextInput::new(cx, "Channel topic")),
            slowmode_input: cx.new(|cx| TextInput::new(cx, "Slowmode seconds")),
            rename_category_input: cx.new(|cx| TextInput::new(cx, "Category name")),
            rename_role_input: cx.new(|cx| TextInput::new(cx, "Role name")),
            server_icon_path_input: cx.new(|cx| TextInput::new(cx, "Server icon file path")),
            show_new_group: false,
            show_new_dm: false,
            show_friends: false,
            show_inbox: false,
            muted_channels: std::collections::HashSet::new(),
            friend_requests_incoming: Vec::new(),
            friend_requests_outgoing: Vec::new(),
            friends_list: Vec::new(),
            show_nitro: false,
            show_shop: false,
            friends_tab: 0,
            show_add_friend: false,
            friends_search_input: cx.new(|cx| TextInput::new(cx, "Username")),
            show_group_manage: false,
            voice_screen_on: false,
            channel_member_input: cx.new(|cx| TextInput::new(cx, "User ID to grant access")),
            new_category_name: cx.new(|cx| TextInput::new(cx, "Category name")),
            selected_channel_id: None,
            channel_mls_id: None,
            encrypted_messages: Vec::new(),
            encrypted_plaintext: std::collections::HashMap::new(),
            messages: Vec::new(),
            messages_scroll: gpui::UniformListScrollHandle::new(),
            encrypted_messages_scroll: gpui::UniformListScrollHandle::new(),
            direct_messages_scroll: gpui::UniformListScrollHandle::new(),
            group_messages_scroll: gpui::UniformListScrollHandle::new(),
            attachment_images: std::collections::HashMap::new(),
            attachment_thumbnails: std::collections::HashMap::new(),
            unread_counts: std::collections::HashMap::new(),
            read_positions: std::collections::HashMap::new(),
            unread_boundary_ms: None,
            server_unread_counts: std::collections::HashMap::new(),
            reactions_by_message: std::collections::HashMap::new(),
            replying_to_id: None,
            replying_to_preview: String::new(),
            show_new_server: false,
            encrypted: true,
            name_input: cx.new(|cx| TextInput::new(cx, "Server name")),
            show_join: false,
            join_code_input: cx.new(|cx| TextInput::new(cx, "Invite code")),
            show_new_channel: false,
            new_channel_name: cx.new(|cx| TextInput::new(cx, "Channel name")),
            create_slowmode_input: cx.new(|cx| TextInput::new(cx, "Slowmode seconds")),
            composer_input: cx.new(|cx| TextInput::new_flat(cx, "Message")),
            editing_message_id: None,
            edit_input: cx.new(|cx| TextInput::new(cx, "Edit message")),
            invite_code: None,
            invites: Vec::new(),
            webhooks: Vec::new(),
            webhook_name_input: cx.new(|cx| TextInput::new(cx, "Webhook name")),
            webhook_token: None,
            mode: HomeMode::default(),
            direct_conversations: Vec::new(),
            selected_conversation_id: None,
            selected_peer: None,
            peer_devices: Vec::new(),
            search_input: cx.new(|cx| TextInput::new(cx, "Username")),
            search_results: Vec::new(),
            direct_messages: Vec::new(),
            direct_plaintext: std::collections::HashMap::new(),
            direct_group_id: None,
            dm_composer: cx.new(|cx| TextInput::new_flat(cx, "Encrypted message")),
            composer_drafts: std::collections::HashMap::new(),
            pending_welcome_count: 0,
            groups: Vec::new(),
            selected_group_id: None,
            group_members: Vec::new(),
            group_messages: Vec::new(),
            group_plaintext: std::collections::HashMap::new(),
            group_mls_id: None,
            group_composer: cx.new(|cx| TextInput::new_flat(cx, "Encrypted group message")),
            group_name_input: cx.new(|cx| TextInput::new(cx, "Group name")),
            rename_group_input: cx.new(|cx| TextInput::new(cx, "New group name")),
            group_members_input: cx.new(|cx| TextInput::new(cx, "User IDs, separated by commas")),
            group_new_member_input: cx.new(|cx| TextInput::new(cx, "User ID to add")),
            pending_group_count: 0,
            realtime_key: None,
            realtime_stop: None,
            realtime_outbound: None,
            online_users: std::collections::HashSet::new(),
            last_typing_sent_ms: None,
            typing_authors: std::collections::HashMap::new(),
            pinned_messages: Vec::new(),
            polls_by_message: std::collections::HashMap::new(),
            show_poll_form: false,
            poll_question_input: cx.new(|cx| TextInput::new(cx, "Poll question")),
            poll_duration_input: cx.new(|cx| TextInput::new(cx, "Duration seconds")),
            poll_option_inputs: (1..=4)
                .map(|i| cx.new(|cx| TextInput::new(cx, &format!("Option {i}"))))
                .collect(),
            user_statuses: std::collections::HashMap::new(),
            avatar_files: std::collections::HashMap::new(),
            blocked_users: std::collections::HashSet::new(),
            avatar_images: std::collections::HashMap::new(),
            pinned_plaintext: std::collections::HashMap::new(),
            show_pinned: false,
            show_members: true,
            show_attach_field: false,
            saved_messages: Vec::new(),
            profile_user: None,
            show_saved: false,
            forwarding_message: None,
            forward_channels: Vec::new(),
            hovered_message: None,
            hovered_channel: None,
            hovered_category: None,
            hovered_conversation: None,
            revealed_spoilers: std::collections::HashSet::new(),
            notifications_mode: crate::client_notifications::load_notifications_mode(),
            show_quick_switch: false,
            quick_query_input: cx.new(|cx| TextInput::new(cx, "Jump to...")),
            last_quick_snapshot: String::new(),
            quick_selected: 0,
            show_shortcuts: false,
            last_composer_snapshot: String::new(),
            status: "Loading servers...".to_string(),
        };
        screen.refresh_servers();
        screen.load_blocked();
        screen.refresh_direct_conversations();
        screen.refresh_pending_count();
        screen.refresh_groups();
        screen.refresh_pending_group_count();
        screen.load_saved_messages();
        screen
    }

    /// Hands the long-lived refresh token to the home screen so the
    /// session can renew itself instead of expiring after 900 s.
    pub fn set_session_refresh(
        &mut self,
        refresh_token: String,
        expires_at_ms: Option<i64>,
        user: UserSummary,
    ) {
        self.refresh_token = Some(refresh_token);
        self.access_token_expires_at_ms = expires_at_ms;
        self.current_user_summary = Some(user);
    }

    /// Refreshes the access token when it is due; on failure the retry is
    /// deferred by a minute so rendering stays cheap.
    fn ensure_fresh_token(&mut self) {
        let Some(refresh_token) = self.refresh_token.clone() else {
            return;
        };
        let now = now_ms();
        if !token_refresh_due(self.access_token_expires_at_ms, now) {
            return;
        }
        match auth_api::refresh(&self.server_url, &refresh_token) {
            Ok(pair) => {
                let expires_at_ms = Some(token_expiry_ms(now, pair.expires_in));
                self.access_token = pair.access_token.clone();
                self.refresh_token = Some(pair.refresh_token.clone());
                self.access_token_expires_at_ms = expires_at_ms;
                self.current_user_id = pair.user.id.clone();
                self.current_user_summary = Some(pair.user.clone());
                let stored = crate::session_store::StoredSession {
                    access_token: pair.access_token.clone(),
                    refresh_token: pair.refresh_token.clone(),
                    expires_at_ms,
                    device_id: (!self.current_device_id.is_empty())
                        .then(|| self.current_device_id.clone()),
                    user: pair.user.clone(),
                };
                let _ = crate::session_store::default_store().save(&stored);
                // Reconnect realtime with the new token on the next start.
                self.realtime_key = None;
            }
            Err(error) => {
                self.access_token_expires_at_ms = Some(now + 60_000);
                self.status = format!("Session refresh failed: {error}");
            }
        }
    }

    fn refresh_servers(&mut self) {
        self.ensure_fresh_token();
        self.refresh_unread_counters();
        match auth_api::list_servers(&self.server_url, &self.access_token) {
            Ok(servers) => {
                self.servers = servers;
                self.load_avatar_images();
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

    fn load_webhooks(&mut self) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.webhooks.clear();
            return;
        };
        match auth_api::list_webhooks(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(hooks) => self.webhooks = hooks,
            Err(_) => self.webhooks.clear(),
        }
    }

    fn create_webhook_action(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .webhook_name_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::create_webhook(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            name.trim(),
        ) {
            Ok(created) => {
                self.webhook_token = Some(created.token);
                self.webhook_name_input.update(cx, |input, _| input.clear());
                self.status = "Webhook created - copy the token now".to_string();
                self.load_webhooks();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_webhook_action(&mut self, webhook_id: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        match auth_api::delete_webhook(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &webhook_id,
        ) {
            Ok(()) => {
                self.status = "Webhook deleted".to_string();
                self.load_webhooks();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_bans(&mut self) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.ban_entries.clear();
            return;
        };
        match auth_api::list_bans(&self.server_url, &self.access_token, &server_id) {
            Ok(bans) => self.ban_entries = bans,
            Err(_) => self.ban_entries.clear(),
        }
    }

    fn ban_member_action(&mut self, user_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::ban_member(
            &self.server_url,
            &self.access_token,
            &server_id,
            &user_id,
            "",
        ) {
            Ok(()) => {
                self.status = "Member banned".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn unban_member_action(&mut self, user_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::unban_member(&self.server_url, &self.access_token, &server_id, &user_id) {
            Ok(()) => {
                self.status = "Member unbanned".to_string();
                self.load_bans();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_audit_entries(&mut self) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.audit_entries.clear();
            return;
        };
        match auth_api::list_audit_entries(&self.server_url, &self.access_token, &server_id) {
            Ok(entries) => self.audit_entries = entries,
            Err(_) => self.audit_entries.clear(),
        }
    }

    fn load_channels(&mut self) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.channels.clear();
            self.server_members.clear();
            self.audit_entries.clear();
            self.webhooks.clear();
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
                if let Ok(categories) =
                    auth_api::list_categories(&self.server_url, &self.access_token, &server_id)
                {
                    self.categories = categories;
                }
                if let Ok(roles) =
                    auth_api::list_roles(&self.server_url, &self.access_token, &server_id)
                {
                    self.roles = roles;
                }
                self.load_audit_entries();
                self.load_bans();
                self.load_webhooks();
                self.voice_counts.clear();
                self.voice_participants_by_channel.clear();
                let voice_channel_ids: Vec<String> = self
                    .channels
                    .iter()
                    .filter(|channel| channel.kind == "voice")
                    .map(|channel| channel.id.clone())
                    .collect();
                for voice_channel_id in voice_channel_ids {
                    if let Ok(participants) = auth_api::list_voice_participants(
                        &self.server_url,
                        &self.access_token,
                        &server_id,
                        &voice_channel_id,
                    ) {
                        self.voice_counts
                            .insert(voice_channel_id.clone(), participants.len() as i64);
                        self.voice_participants_by_channel
                            .insert(voice_channel_id.clone(), participants);
                    }
                }
                if let Ok(mut members) =
                    auth_api::list_server_members(&self.server_url, &self.access_token, &server_id)
                {
                    sort_members_by_role(&mut members);
                    for member in &members {
                        if member.status_text.is_empty() {
                            self.user_statuses.remove(&member.user_id);
                        } else {
                            self.user_statuses
                                .insert(member.user_id.clone(), member.status_text.clone());
                        }
                        match &member.avatar_file_id {
                            Some(file_id) => {
                                self.avatar_files
                                    .insert(member.user_id.clone(), file_id.clone());
                            }
                            None => {
                                self.avatar_files.remove(&member.user_id);
                            }
                        }
                    }
                    self.server_members = members;
                    self.load_invites();
                    self.load_avatar_images();
                }
            }
            Err(error) => self.status = error,
        }
    }

    fn set_member_timeout_action(
        &mut self,
        user_id: String,
        timeout_seconds: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::set_member_timeout(
            &self.server_url,
            &self.access_token,
            &server_id,
            &user_id,
            timeout_seconds,
        ) {
            Ok(until_ms) => {
                self.status = if until_ms.is_some() {
                    "Member timed out".to_string()
                } else {
                    "Timeout lifted".to_string()
                };
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn remove_member(&mut self, user_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::remove_server_member(
            &self.server_url,
            &self.access_token,
            &server_id,
            &user_id,
        ) {
            Ok(()) => {
                self.status = if user_id == self.current_user_id {
                    "You left the server".to_string()
                } else {
                    "Member removed".to_string()
                };
                if user_id == self.current_user_id {
                    self.selected_server_id = None;
                    self.selected_channel_id = None;
                    self.channels.clear();
                    self.server_members.clear();
                }
                self.refresh_servers();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn group_members_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut list = div()
            .id("group-members-scroll")
            .flex_1()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll();
        for member in &self.group_members {
            let is_me = member.user_id == self.current_user_id;
            let label = if is_me {
                "You".to_string()
            } else {
                member.display_name.clone()
            };
            let online = self.online_users.contains(&member.user_id);
            let profile_member = member.clone();
            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .child(
                            if let Some(image) = member
                                .avatar_file_id
                                .as_ref()
                                .and_then(|fid| self.avatar_images.get(fid))
                            {
                                div()
                                    .w(gpui::px(32.0))
                                    .h(gpui::px(32.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .child(
                                        gpui::img(gpui::ImageSource::Render(image.clone()))
                                            .w(gpui::px(32.0))
                                            .h(gpui::px(32.0)),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .w(gpui::px(32.0))
                                    .h(gpui::px(32.0))
                                    .rounded_full()
                                    .bg(rgba(author_color(&member.user_id)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(rgba(0xffffffff))
                                    .child(avatar_initials(&label))
                                    .into_any_element()
                            },
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(gpui::px(0.0))
                                .right(gpui::px(0.0))
                                .w(gpui::px(10.0))
                                .h(gpui::px(10.0))
                                .rounded_full()
                                .bg(rgba(if online {
                                    crate::theme::SUCCESS
                                } else {
                                    crate::theme::TEXT_MUTED
                                }))
                                .border_2()
                                .border_color(rgba(crate::theme::BG_PANEL)),
                        ),
                )
                .child(
                    div()
                        .id(format!("profile-open-group-{}", member.user_id))
                        .flex()
                        .flex_col()
                        .flex_1()
                        .cursor_pointer()
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.open_profile(profile_member.clone(), cx)
                        }))
                        .child(div().text_sm().child(label.clone()))
                        .child(
                            if let Some(status) = self
                                .user_statuses
                                .get(&member.user_id)
                                .filter(|status| !status.is_empty())
                                .or_else(|| {
                                    (!member.status_text.is_empty()).then_some(&member.status_text)
                                })
                            {
                                div()
                                    .text_xs()
                                    .text_color(rgba(crate::theme::TEXT_SECONDARY))
                                    .child(status.clone())
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            },
                        ),
                );
            list = list.child(row);
        }
        div()
            .w(gpui::px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgba(crate::theme::BG_PANEL))
            .border_l_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .child(format!("MEMBERS \u{2014} {}", self.group_members.len())),
            )
            .child(list)
    }

    fn members_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let my_role = self
            .servers
            .iter()
            .find(|server| Some(&server.id) == self.selected_server_id.as_ref())
            .map(|server| server.role.clone())
            .unwrap_or_default();
        let can_kick = my_role == "owner" || my_role == "admin";
        let mut list = div()
            .id("members-scroll")
            .flex_1()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll();
        let mut member_sections: Vec<(String, Vec<&MemberSummary>)> = Vec::new();
        for (heading, role_name) in [("Owner", "owner"), ("Admin", "admin"), ("Member", "member")] {
            let online_members: Vec<&MemberSummary> = self
                .server_members
                .iter()
                .filter(|member| {
                    member.role == role_name && self.online_users.contains(&member.user_id)
                })
                .collect();
            if !online_members.is_empty() {
                member_sections.push((heading.to_string(), online_members));
            }
        }
        let offline_members: Vec<&MemberSummary> = self
            .server_members
            .iter()
            .filter(|member| !self.online_users.contains(&member.user_id))
            .collect();
        if !offline_members.is_empty() {
            member_sections.push(("Offline".to_string(), offline_members));
        }
        if member_sections.is_empty() && !self.server_members.is_empty() {
            member_sections.push(("Member".to_string(), self.server_members.iter().collect()));
        }
        for (heading, section_members) in &member_sections {
            list = list.child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgba(crate::theme::TEXT_SECONDARY))
                    .pt_2()
                    .child(format!(
                        "{} \u{2014} {}",
                        heading.to_uppercase(),
                        section_members.len()
                    )),
            );
            for member in section_members {
                let is_me = member.user_id == self.current_user_id;
                let label = if is_me {
                    "You".to_string()
                } else {
                    member.display_name.clone()
                };
                let online = self.online_users.contains(&member.user_id);
                let profile_member = (*member).clone();
                let mut row = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .child(
                                if let Some(image) = member
                                    .avatar_file_id
                                    .as_ref()
                                    .and_then(|fid| self.avatar_images.get(fid))
                                {
                                    div()
                                        .w(gpui::px(32.0))
                                        .h(gpui::px(32.0))
                                        .rounded_full()
                                        .overflow_hidden()
                                        .child(
                                            gpui::img(gpui::ImageSource::Render(image.clone()))
                                                .w(gpui::px(32.0))
                                                .h(gpui::px(32.0)),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .w(gpui::px(32.0))
                                        .h(gpui::px(32.0))
                                        .rounded_full()
                                        .bg(rgba(author_color(&member.user_id)))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(rgba(0xffffffff))
                                        .child(avatar_initials(&label))
                                        .into_any_element()
                                },
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom(gpui::px(0.0))
                                    .right(gpui::px(0.0))
                                    .w(gpui::px(10.0))
                                    .h(gpui::px(10.0))
                                    .rounded_full()
                                    .bg(rgba(if online {
                                        crate::theme::SUCCESS
                                    } else {
                                        crate::theme::TEXT_MUTED
                                    }))
                                    .border_2()
                                    .border_color(rgba(crate::theme::BG_PANEL)),
                            ),
                    )
                    .child(
                        div()
                            .id(format!("profile-open-{}", member.user_id))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .cursor_pointer()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.open_profile(profile_member.clone(), cx)
                            }))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(match member.color {
                                        Some(color) => rgba((color << 8) | 0xff),
                                        None => rgba(crate::theme::TEXT),
                                    })
                                    .child(label.clone()),
                            )
                            .child(
                                if let Some(status) = self
                                    .user_statuses
                                    .get(&member.user_id)
                                    .filter(|status| !status.is_empty())
                                    .or_else(|| {
                                        (!member.status_text.is_empty())
                                            .then_some(&member.status_text)
                                    })
                                {
                                    div()
                                        .text_xs()
                                        .text_color(rgba(crate::theme::TEXT_SECONDARY))
                                        .child(status.clone())
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                },
                            ),
                    );
                if is_me && my_role != "owner" {
                    let user_id = member.user_id.clone();
                    row = row.child(
                        div()
                            .id("leave-server")
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::DANGER))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.remove_member(user_id.clone(), cx)
                            }))
                            .child("Leave"),
                    );
                } else if can_kick && !is_me {
                    let timeout_user_id = member.user_id.clone();
                    let timed_out = member
                        .timeout_until_ms
                        .is_some_and(|until| until > now_ms());
                    row = row.child(
                        div()
                            .id(format!("timeout-{}", member.user_id))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::BG_RAISED))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.set_member_timeout_action(
                                    timeout_user_id.clone(),
                                    if timed_out { 0 } else { 300 },
                                    cx,
                                )
                            }))
                            .child(if timed_out {
                                "Lift timeout"
                            } else {
                                "Timeout 5m"
                            }),
                    );
                    let ban_user_id = member.user_id.clone();
                    row = row.child(
                        div()
                            .id(format!("ban-{}", member.user_id))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::DANGER))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.ban_member_action(ban_user_id.clone(), cx)
                            }))
                            .child("Ban"),
                    );
                    let user_id = member.user_id.clone();
                    row = row.child(
                        div()
                            .id(format!("kick-{}", member.user_id))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::BG_RAISED))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.remove_member(user_id.clone(), cx)
                            }))
                            .child("Kick"),
                    );
                }
                if !is_me {
                    let blocked_id = member.user_id.clone();
                    let is_blocked = self.blocked_users.contains(&member.user_id);
                    row = row.child(
                        div()
                            .id(format!(
                                "{}-{}",
                                if is_blocked { "unblock" } else { "block" },
                                member.user_id
                            ))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if is_blocked {
                                rgba(crate::theme::BG_RAISED)
                            } else {
                                rgba(crate::theme::DANGER)
                            })
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.toggle_block_user(blocked_id.clone(), cx)
                            }))
                            .child(if is_blocked { "Unblock" } else { "Block" }),
                    );
                }
                let row = if online { row } else { row.opacity(0.45) };
                list = list.child(row);
            }
        }
        div()
            .w(gpui::px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .px_2()
            .py_3()
            .bg(rgba(crate::theme::BG_PANEL))
            .border_l_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgba(crate::theme::TEXT_SECONDARY))
                    .child(format!("Members — {}", self.server_members.len())),
            )
            .child(list)
    }

    fn select_server(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.selected_server_id = Some(server_id);
        self.selected_channel_id = None;
        self.messages.clear();
        self.stop_realtime();
        self.channels.clear();
        self.channel_members.clear();
        self.profile_user = None;
        self.load_channels();
        cx.notify();
    }

    fn active_composer(&self) -> Entity<TextInput> {
        match self.mode {
            HomeMode::Servers => self.composer_input.clone(),
            HomeMode::Direct => self.dm_composer.clone(),
            HomeMode::Groups => self.group_composer.clone(),
        }
    }

    fn current_draft_key(&self) -> Option<String> {
        match self.mode {
            HomeMode::Servers => self
                .selected_channel_id
                .as_ref()
                .map(|id| Self::unread_key("channel", id)),
            HomeMode::Direct => self
                .selected_conversation_id
                .as_ref()
                .map(|id| Self::unread_key("direct", id)),
            HomeMode::Groups => self
                .selected_group_id
                .as_ref()
                .map(|id| Self::unread_key("group", id)),
        }
    }

    fn stash_current_draft(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.current_draft_key() else {
            return;
        };
        let text = self
            .active_composer()
            .read_with(cx, |input, _| input.content().to_string());
        if text.is_empty() {
            self.composer_drafts.remove(&key);
        } else {
            self.composer_drafts.insert(key, text);
        }
    }

    fn restore_current_draft(&mut self, cx: &mut Context<Self>) {
        let text = self
            .current_draft_key()
            .and_then(|key| self.composer_drafts.get(&key).cloned())
            .unwrap_or_default();
        self.active_composer()
            .update(cx, |input, _| input.set_content(&text));
    }

    fn clear_current_draft(&mut self) {
        if let Some(key) = self.current_draft_key() {
            self.composer_drafts.remove(&key);
        }
    }

    fn select_channel(&mut self, channel_id: String, cx: &mut Context<Self>) {
        self.stash_current_draft(cx);
        if let Some(category_id) = self
            .channels
            .iter()
            .find(|channel| channel.id == channel_id)
            .and_then(|channel| channel.category_id.clone())
        {
            self.collapsed_categories.remove(&category_id);
        }
        self.typing_authors.clear();
        self.replying_to_id = None;
        self.replying_to_preview.clear();
        self.selected_channel_id = Some(channel_id.clone());
        self.restore_current_draft(cx);
        self.channel_mls_id =
            crate::mls_session::load_group_map(&crate::mls_session::group_map_path())
                .get(&channel_id)
                .cloned();
        if self.selected_server_encrypted() && self.channel_mls_id.is_none() {
            self.maybe_join_pending_channel_welcome();
        }
        if self.selected_server_encrypted() && self.channel_mls_id.is_some() {
            if let Some(server_id) = self.selected_server_id.clone() {
                let channel_id = channel_id.clone();
                self.sync_encrypted_channel(&server_id, &channel_id);
            }
        }
        self.refresh_voice_participants();
        self.show_pinned = false;
        self.load_messages();
        self.load_channel_members();
        self.load_pins();
        self.start_realtime_listener(cx);
        cx.notify();
    }

    fn selected_server_encrypted(&self) -> bool {
        self.selected_server_id.as_ref().is_some_and(|server_id| {
            self.servers
                .iter()
                .find(|server| &server.id == server_id)
                .is_some_and(|server| server.encryption_mode == "encrypted")
        })
    }

    fn maybe_join_pending_channel_welcome(&mut self) {
        let Some(channel_id) = self.selected_channel_id.clone() else {
            return;
        };
        let pending =
            match auth_api::list_pending_channel_welcomes(&self.server_url, &self.access_token) {
                Ok(pending) => pending,
                Err(_) => return,
            };
        let Some(welcome) = pending
            .into_iter()
            .find(|welcome| welcome.channel_id == channel_id)
        else {
            return;
        };

        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    return;
                }
            };
        let welcome_bytes = match STANDARD.decode(&welcome.welcome_b64) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("invalid welcome from server: {error}");
                return;
            }
        };
        let group_id = match crate::mls_session::join_direct(&provider, &welcome_bytes) {
            Ok(group_id) => group_id,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        if let Err(error) = auth_api::mark_channel_welcome_consumed(
            &self.server_url,
            &self.access_token,
            &welcome.id,
        ) {
            self.status = error;
            return;
        }

        let mut map = crate::mls_session::load_group_map(&crate::mls_session::group_map_path());
        map.insert(channel_id, group_id.clone());
        let _ = crate::mls_session::save_group_map(&crate::mls_session::group_map_path(), &map);
        self.channel_mls_id = Some(group_id);
    }

    fn establish_encrypted_channel(&mut self, server_id: &str, channel_id: &str) -> bool {
        let members = match auth_api::list_accessible_channel_members(
            &self.server_url,
            &self.access_token,
            server_id,
            channel_id,
        ) {
            Ok(members) => members,
            Err(error) => {
                self.status = error;
                return false;
            }
        };

        let mut key_packages: Vec<(String, Vec<u8>)> = Vec::new();
        for member in members
            .iter()
            .filter(|member| member.user_id != self.current_user_id)
        {
            let devices = match auth_api::list_user_devices(
                &self.server_url,
                &self.access_token,
                &member.user_id,
            ) {
                Ok(devices) => devices,
                Err(error) => {
                    self.status = error;
                    return false;
                }
            };
            let Some(device) = devices.iter().find(|device| !device.revoked) else {
                self.status = format!("user {} has no active device", member.username);
                return false;
            };
            let package = match auth_api::fetch_next_key_package(
                &self.server_url,
                &self.access_token,
                &device.id,
            ) {
                Ok(response) => match STANDARD.decode(&response.key_package_b64) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        self.status = format!("invalid key package from server: {error}");
                        return false;
                    }
                },
                Err(error) => {
                    self.status = error;
                    return false;
                }
            };
            key_packages.push((member.user_id.clone(), package));
        }

        let Some(keys) = self.device_keys_or_status() else {
            return false;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    return false;
                }
            };
        let (credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    return false;
                }
            };
        let kp_refs: Vec<&[u8]> = key_packages
            .iter()
            .map(|(_, bytes)| bytes.as_slice())
            .collect();
        let (group_id, welcome_bytes, commit_bytes) =
            match crate::mls_session::establish_group(&provider, &credential, &signer, &kp_refs) {
                Ok(result) => result,
                Err(error) => {
                    self.status = error;
                    return false;
                }
            };

        if !welcome_bytes.is_empty() {
            for (member_id, _) in &key_packages {
                if let Err(error) = auth_api::store_channel_welcome(
                    &self.server_url,
                    &self.access_token,
                    server_id,
                    channel_id,
                    member_id,
                    &welcome_bytes,
                    &commit_bytes,
                ) {
                    self.status = error;
                    return false;
                }
            }
            if let Err(error) = auth_api::store_channel_commit(
                &self.server_url,
                &self.access_token,
                server_id,
                channel_id,
                &commit_bytes,
            ) {
                self.status = error;
                return false;
            }
        }

        let mut map = crate::mls_session::load_group_map(&crate::mls_session::group_map_path());
        map.insert(channel_id.to_string(), group_id.clone());
        let _ = crate::mls_session::save_group_map(&crate::mls_session::group_map_path(), &map);
        self.channel_mls_id = Some(group_id);
        true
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
        let (target_id, key) = match self.mode {
            HomeMode::Servers => match self.selected_channel_id.clone() {
                Some(channel_id) => {
                    let key = format!("channel:{channel_id}");
                    (channel_id, key)
                }
                None => return,
            },
            HomeMode::Direct => match self.selected_conversation_id.clone() {
                Some(conversation_id) => {
                    let key = format!("direct:{conversation_id}");
                    (conversation_id, key)
                }
                None => return,
            },
            HomeMode::Groups => match self.selected_group_id.clone() {
                Some(group_id) => {
                    let key = format!("group:{group_id}");
                    (group_id, key)
                }
                None => return,
            },
        };
        if self.realtime_key.as_deref() == Some(key.as_str()) {
            return;
        }
        self.stop_realtime();

        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (receiver, outbound, _handle) = crate::realtime_client::spawn_listener(
            self.server_url.clone(),
            self.access_token.clone(),
            vec![target_id],
            stop.clone(),
        );
        self.realtime_stop = Some(stop);
        self.realtime_outbound = Some(outbound);
        self.realtime_key = Some(key);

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
                if screen.show_quick_switch {
                    let content = screen
                        .quick_query_input
                        .read_with(cx, |input, _| input.content().to_string());
                    if content != screen.last_quick_snapshot {
                        screen.last_quick_snapshot = content;
                        screen.quick_selected = 0;
                        changed = true;
                    }
                }
                let voice_dropped = screen
                    .voice_client
                    .as_ref()
                    .is_some_and(|client| !client.is_connected());
                if voice_dropped {
                    let rejoin_target = if should_auto_rejoin_voice(
                        screen.joined_voice_channel_id.as_deref(),
                        screen.selected_channel_id.as_deref(),
                        false,
                    ) {
                        screen
                            .selected_server_id
                            .clone()
                            .zip(screen.joined_voice_channel_id.clone())
                    } else {
                        None
                    };
                    if let Some(client) = screen.voice_client.take() {
                        client.stop();
                    }
                    let mut rejoined = false;
                    if let Some((server_id, channel_id)) = rejoin_target {
                        screen.join_voice_channel(&server_id, &channel_id, cx);
                        rejoined = screen.voice_client.is_some();
                        if rejoined {
                            screen.status = "Reconnected to voice".to_string();
                        }
                    }
                    if !rejoined {
                        if let (Some(server_id), Some(channel_id)) = (
                            screen.selected_server_id.clone(),
                            screen.joined_voice_channel_id.clone(),
                        ) {
                            let _ = auth_api::leave_voice_channel(
                                &screen.server_url,
                                &screen.access_token,
                                &server_id,
                                &channel_id,
                            );
                        }
                        screen.joined_voice_channel_id = None;
                        screen.active_call_kind = None;
                        screen.voice_camera_published = false;
                        screen.voice_camera_capture_stopped = false;
                        screen.voice_screen_published = false;
                        screen.voice_screen_capture_stopped = false;
                        screen.refresh_voice_participants();
                        screen.status = "Voice disconnected".to_string();
                    }
                    changed = true;
                }
                let current_speaking = screen
                    .voice_client
                    .as_ref()
                    .map(|client| client.speaking_identities());
                if let Some(current) = current_speaking {
                    if crate::voice_client::speaking_set_changed(
                        &screen.voice_speaking_snapshot,
                        &current,
                    ) {
                        screen.voice_speaking_snapshot = current;
                        changed = true;
                    }
                }
                if let Some(frames) = screen
                    .voice_client
                    .as_ref()
                    .map(|client| client.video_frames())
                {
                    let pointers = video_frame_pointers(&frames);
                    if video_frames_changed(&screen.voice_frame_snapshot, &pointers) {
                        screen.voice_frame_snapshot = pointers;
                        changed = true;
                    }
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
        let (channel_id, composer) = match self.mode {
            HomeMode::Servers => match self.selected_channel_id.clone() {
                Some(channel_id) => (channel_id, self.composer_input.clone()),
                None => return false,
            },
            HomeMode::Direct => match self.selected_conversation_id.clone() {
                Some(conversation_id) => (conversation_id, self.dm_composer.clone()),
                None => return false,
            },
            HomeMode::Groups => match self.selected_group_id.clone() {
                Some(group_id) => (group_id, self.group_composer.clone()),
                None => return false,
            },
        };
        let Some(outbound) = &self.realtime_outbound else {
            return false;
        };
        let content = composer.read_with(cx, |input, _| input.content().to_string());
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

    fn unread_key(context_kind: &str, context_id: &str) -> String {
        format!("{context_kind}:{context_id}")
    }

    fn unread_for(&self, context_kind: &str, context_id: &str) -> i64 {
        self.unread_counts
            .get(&Self::unread_key(context_kind, context_id))
            .copied()
            .unwrap_or(0)
    }

    fn refresh_unread_counters(&mut self) {
        if let Ok(positions) = auth_api::list_read_positions(&self.server_url, &self.access_token) {
            self.read_positions = positions
                .into_iter()
                .map(|position| {
                    (
                        Self::unread_key(&position.context_kind, &position.context_id),
                        position.last_read_at_ms,
                    )
                })
                .collect();
        }
        if let Ok(counters) = auth_api::list_unread_counters(&self.server_url, &self.access_token) {
            self.server_unread_counts = server_unread_totals(&counters);
            self.unread_counts = counters
                .into_iter()
                .map(|counter| {
                    (
                        Self::unread_key(&counter.context_kind, &counter.context_id),
                        counter.unread_count,
                    )
                })
                .collect();
        }
    }

    fn mark_context_read(&mut self, context_kind: &str, context_id: &str, last_read_at_ms: i64) {
        if last_read_at_ms > 0 {
            let _ = auth_api::mark_read(
                &self.server_url,
                &self.access_token,
                context_kind,
                context_id,
                last_read_at_ms,
            );
        }
        self.refresh_unread_counters();
    }

    pub(crate) fn set_notifications_mode(
        &mut self,
        mode: crate::client_notifications::NotificationsMode,
    ) {
        self.notifications_mode = mode;
    }

    fn notify_for_event(&self, context_kind: &str, author_id: Option<&str>, preview: &str) {
        let mentions_me = self.current_user_summary.as_ref().is_some_and(|user| {
            crate::client_notifications::preview_mentions_user(preview, &user.username)
        }) || discord_core::messages::contains_mass_mention(preview);
        if crate::client_notifications::should_notify_for_mode(
            self.notifications_mode,
            author_id,
            &self.current_user_id,
            mentions_me,
        ) {
            crate::client_notifications::show_notification(context_kind, preview);
        }
    }

    fn apply_realtime_event(&mut self, event: discord_core::realtime::RealtimeEvent) {
        match event.event_type.as_str() {
            "connection.resynced" => {
                match self.mode {
                    HomeMode::Servers => self.load_messages(),
                    HomeMode::Direct => self.load_direct_messages(),
                    HomeMode::Groups => self.load_group_messages(),
                }
                self.refresh_unread_counters();
                return;
            }
            "channel.pinned" | "channel.unpinned" => {
                if self.mode == HomeMode::Servers
                    && self.selected_channel_id.as_deref() == Some(event.channel_id.as_str())
                {
                    self.load_pins();
                }
                return;
            }
            "poll.created" | "poll.voted" | "poll.deleted" => {
                if self.mode == HomeMode::Servers
                    && self.selected_channel_id.as_deref() == Some(event.channel_id.as_str())
                {
                    if event.event_type == "poll.created" {
                        self.load_messages();
                    }
                    self.load_polls();
                }
                return;
            }
            "voice.joined" | "voice.left" => {
                if self.mode == HomeMode::Servers {
                    self.refresh_voice_participants();
                    self.refresh_voice_count(&event.channel_id.clone());
                }
                return;
            }
            "typing.start" => {
                let matches = match self.mode {
                    HomeMode::Servers => {
                        self.selected_channel_id.as_deref() == Some(event.channel_id.as_str())
                    }
                    HomeMode::Direct => {
                        self.selected_conversation_id.as_deref() == Some(event.channel_id.as_str())
                    }
                    HomeMode::Groups => {
                        self.selected_group_id.as_deref() == Some(event.channel_id.as_str())
                    }
                };
                if matches {
                    if let Some(author_id) = event.author_id.as_deref() {
                        if author_id != self.current_user_id {
                            self.typing_authors
                                .insert(author_id.to_string(), now_ms() + 4_000);
                        }
                    }
                }
                return;
            }
            "direct_message.created" => {
                if let Some(author_id) = event.author_id.clone() {
                    self.typing_authors.remove(&author_id);
                }
                if self.selected_conversation_id.as_deref() == Some(event.channel_id.as_str()) {
                    self.load_direct_messages();
                } else {
                    self.refresh_unread_counters();
                    let author = event.author_id.clone();
                    self.notify_for_event(
                        "direct",
                        author.as_deref(),
                        "You received an encrypted message",
                    );
                }
                return;
            }
            "direct_message.updated" | "direct_message.deleted" => {
                if self.selected_conversation_id.as_deref() == Some(event.channel_id.as_str()) {
                    self.load_direct_messages();
                }
                return;
            }
            "encrypted_channel_message.created" => {
                if let Some(author_id) = event.author_id.clone() {
                    self.typing_authors.remove(&author_id);
                }
                if self.mode == HomeMode::Servers
                    && self.selected_channel_id.as_deref() == Some(event.channel_id.as_str())
                {
                    self.load_encrypted_channel_messages();
                } else {
                    self.refresh_unread_counters();
                    let author = event.author_id.clone();
                    self.notify_for_event(
                        "group",
                        author.as_deref(),
                        "You received an encrypted message",
                    );
                }
                return;
            }
            "encrypted_channel_message.updated" | "encrypted_channel_message.deleted" => {
                if self.mode == HomeMode::Servers
                    && self.selected_channel_id.as_deref() == Some(event.channel_id.as_str())
                {
                    self.load_encrypted_channel_messages();
                }
                return;
            }
            "group_message.created" => {
                if let Some(author_id) = event.author_id.clone() {
                    self.typing_authors.remove(&author_id);
                }
                if self.mode == HomeMode::Groups
                    && self.selected_group_id.as_deref() == Some(event.channel_id.as_str())
                {
                    self.load_group_messages();
                } else {
                    self.refresh_unread_counters();
                    let author = event.author_id.clone();
                    self.notify_for_event(
                        "group",
                        author.as_deref(),
                        "You received an encrypted message",
                    );
                }
                return;
            }
            "group_message.updated" | "group_message.deleted" => {
                if self.mode == HomeMode::Groups
                    && self.selected_group_id.as_deref() == Some(event.channel_id.as_str())
                {
                    self.load_group_messages();
                }
                return;
            }
            "presence.status" => {
                if let (Some(author_id), Some(status_text)) =
                    (event.author_id.clone(), event.status_text.clone())
                {
                    if status_text.is_empty() {
                        self.user_statuses.remove(&author_id);
                    } else {
                        self.user_statuses.insert(author_id, status_text);
                    }
                }
                return;
            }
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
            if event.event_type == "message.created" {
                self.refresh_unread_counters();
                let author = event.author_id.clone();
                let preview = event
                    .message
                    .as_ref()
                    .map(|message| message.body.clone())
                    .unwrap_or_default();
                self.notify_for_event("channel", author.as_deref(), &preview);
            }
            return;
        }
        match event.event_type.as_str() {
            "message.created" => {
                if let Some(author_id) = event.author_id.clone() {
                    self.typing_authors.remove(&author_id);
                }
                if let Some(message) = event.message {
                    if !self.blocked_users.contains(&message.author_id)
                        && self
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
            _ => {}
        }
    }

    fn quoted_text(&self, context_kind: &str, target_id: &str) -> Option<String> {
        match context_kind {
            "direct" => self.direct_plaintext.get(target_id).cloned(),
            "group" => self.group_plaintext.get(target_id).cloned(),
            _ => self
                .messages
                .iter()
                .find(|message| message.id == target_id)
                .map(|message| message.body.clone())
                .or_else(|| {
                    self.encrypted_plaintext
                        .get(target_id)
                        .cloned()
                        .map(|text| {
                            parse_encrypted_poll_create(&text)
                                .map(|(question, _, _)| question)
                                .unwrap_or(text)
                        })
                }),
        }
    }

    fn quote_element(
        &self,
        context_kind: &str,
        reply_to_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(target_id) = reply_to_id else {
            return div().into_any_element();
        };
        let Some(text) = self.quoted_text(context_kind, target_id) else {
            return div()
                .text_sm()
                .text_color(rgba(0xa6adc8ff))
                .child("[quoted message unavailable]")
                .into_any_element();
        };
        let preview: String = if text.chars().count() > 80 {
            let mut truncated: String = text.chars().take(80).collect();
            truncated.push('…');
            truncated
        } else {
            text
        };
        let jump_target = target_id.to_string();
        let jump_kind = context_kind.to_string();
        div()
            .id(format!("reply-jump-{target_id}"))
            .cursor_pointer()
            .on_click(cx.listener(move |screen, _, _, cx| {
                let ids: Vec<String> = match jump_kind.as_str() {
                    "direct" => screen
                        .direct_messages
                        .iter()
                        .map(|message| message.id.clone())
                        .collect(),
                    "group" => screen
                        .group_messages
                        .iter()
                        .map(|message| message.id.clone())
                        .collect(),
                    _ => {
                        if screen.selected_server_encrypted() {
                            screen
                                .encrypted_messages
                                .iter()
                                .map(|message| message.id.clone())
                                .collect()
                        } else {
                            screen
                                .messages
                                .iter()
                                .map(|message| message.id.clone())
                                .collect()
                        }
                    }
                };
                if let Some(ix) = reply_jump_index(&ids, &jump_target) {
                    match jump_kind.as_str() {
                        "direct" => screen
                            .direct_messages_scroll
                            .scroll_to_item(ix, gpui::ScrollStrategy::Center),
                        "group" => screen
                            .group_messages_scroll
                            .scroll_to_item(ix, gpui::ScrollStrategy::Center),
                        _ => {
                            if screen.selected_server_encrypted() {
                                screen
                                    .encrypted_messages_scroll
                                    .scroll_to_item(ix, gpui::ScrollStrategy::Center)
                            } else {
                                screen
                                    .messages_scroll
                                    .scroll_to_item(ix, gpui::ScrollStrategy::Center)
                            }
                        }
                    }
                }
                cx.notify();
            }))
            .border_l_2()
            .border_color(rgba(0x5865f2ff))
            .px_2()
            .text_sm()
            .text_color(rgba(0xa6adc8ff))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .child("↩ ")
                    .child(self.message_body_element(&preview, target_id, cx)),
            )
            .into_any_element()
    }

    fn scroll_to_newest(&self, handle: &gpui::UniformListScrollHandle, item_count: usize) {
        if let Some(ix) = newest_scroll_target(item_count) {
            handle.scroll_to_item(ix, gpui::ScrollStrategy::Bottom);
        }
    }

    fn older_messages_button(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .w_full()
            .px_4()
            .py_2()
            .flex()
            .flex_row()
            .justify_center()
            .child(
                div()
                    .id("load-older-messages")
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_RAISED))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.load_older_messages();
                        cx.notify();
                    }))
                    .child("Load older messages"),
            )
    }

    /// When the user scrolls back to the very top of the message list,
    /// loads the next older page once (re-armed after leaving the top)
    /// and keeps the previously-first message at the top.
    fn maybe_auto_load_older(&mut self) {
        let (top_index, len) = self.active_list_scroll_state();
        if top_index > 0 {
            self.auto_load_armed = true;
            return;
        }
        if !auto_load_fires(top_index, self.auto_load_armed, self.history_exhausted, len) {
            return;
        }
        self.auto_load_armed = false;
        self.load_older_messages();
        let added = self.active_list_len().saturating_sub(len);
        if added > 0 {
            self.active_scroll_handle()
                .scroll_to_item_strict(added, gpui::ScrollStrategy::Top);
        }
    }

    fn active_list_scroll_state(&self) -> (usize, usize) {
        match self.mode {
            HomeMode::Servers => {
                if self.selected_server_encrypted() {
                    (
                        self.encrypted_messages_scroll.logical_scroll_top_index(),
                        self.encrypted_messages.len(),
                    )
                } else {
                    (
                        self.messages_scroll.logical_scroll_top_index(),
                        self.messages.len(),
                    )
                }
            }
            HomeMode::Direct => (
                self.direct_messages_scroll.logical_scroll_top_index(),
                self.direct_messages.len(),
            ),
            HomeMode::Groups => (
                self.group_messages_scroll.logical_scroll_top_index(),
                self.group_messages.len(),
            ),
        }
    }

    fn active_list_len(&self) -> usize {
        match self.mode {
            HomeMode::Servers => {
                if self.selected_server_encrypted() {
                    self.encrypted_messages.len()
                } else {
                    self.messages.len()
                }
            }
            HomeMode::Direct => self.direct_messages.len(),
            HomeMode::Groups => self.group_messages.len(),
        }
    }

    fn active_scroll_handle(&self) -> &gpui::UniformListScrollHandle {
        match self.mode {
            HomeMode::Servers => {
                if self.selected_server_encrypted() {
                    &self.encrypted_messages_scroll
                } else {
                    &self.messages_scroll
                }
            }
            HomeMode::Direct => &self.direct_messages_scroll,
            HomeMode::Groups => &self.group_messages_scroll,
        }
    }

    fn load_older_messages(&mut self) {
        self.auto_load_armed = false;
        match self.mode {
            HomeMode::Servers => {
                if self.selected_server_encrypted() {
                    self.load_older_encrypted_channel_messages();
                } else {
                    self.load_older_plain_messages();
                }
            }
            HomeMode::Direct => self.load_older_direct_messages(),
            HomeMode::Groups => self.load_older_group_messages(),
        }
    }

    fn load_older_plain_messages(&mut self) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        let Some(before) = oldest_created_ms(&self.messages, |m| m.created_at_ms) else {
            return;
        };
        match auth_api::list_messages(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            50,
            Some(before),
        ) {
            Ok(page) => {
                let added =
                    append_older_page(&mut self.messages, page, |m: &MessageSummary| m.id.as_str());
                self.history_exhausted = added == 0;
                self.rebuild_encrypted_polls();
                self.status = if added == 0 {
                    "No older messages".to_string()
                } else {
                    format!("Loaded {added} older message(s)")
                };
                if added > 0 {
                    self.load_attachment_images();
                    self.load_reactions_for("channel", &channel_id);
                }
            }
            Err(error) => self.status = error,
        }
    }

    fn load_older_encrypted_channel_messages(&mut self) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        let Some(before) = oldest_created_ms(&self.encrypted_messages, |m| m.created_at_ms) else {
            return;
        };
        let page = match auth_api::list_encrypted_channel_messages(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            50,
            Some(before),
        ) {
            Ok(page) => page,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        if let Some(group_mls_id) = self.channel_mls_id.clone() {
            if let Ok(provider) =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
            {
                if let Ok(commits) = auth_api::list_channel_commits(
                    &self.server_url,
                    &self.access_token,
                    &server_id,
                    &channel_id,
                ) {
                    for commit in &commits {
                        if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                            let _ = crate::mls_session::apply_commit(
                                &provider,
                                &group_mls_id,
                                &commit_bytes,
                            );
                        }
                    }
                }
                let pairs: Vec<(&str, &str)> = page
                    .iter()
                    .map(|m| (m.id.as_str(), m.ciphertext_b64.as_str()))
                    .collect();
                self.encrypted_plaintext
                    .extend(decrypt_page(&provider, &group_mls_id, &pairs));
            }
        }
        let added = append_older_page(
            &mut self.encrypted_messages,
            page,
            |m: &discord_core::servers::EncryptedChannelMessageSummary| m.id.as_str(),
        );
        self.history_exhausted = added == 0;
        self.status = if added == 0 {
            "No older messages".to_string()
        } else {
            format!("Loaded {added} older message(s)")
        };
        if added > 0 {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()).ok();
            let ids: Vec<String> = self
                .encrypted_messages
                .iter()
                .flat_map(|m| m.attachment_ids.iter().cloned())
                .collect();
            let group_id = self.channel_mls_id.clone();
            for file_id in ids {
                self.fetch_attachment_image(provider.as_ref(), group_id.as_deref(), &file_id);
            }
            self.load_reactions_for("channel", &channel_id);
        }
    }

    fn load_older_direct_messages(&mut self) {
        let Some(conversation_id) = self.selected_conversation_id.clone() else {
            return;
        };
        let Some(before) = oldest_created_ms(&self.direct_messages, |m| m.created_at_ms) else {
            return;
        };
        let page = match auth_api::list_direct_messages(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            50,
            Some(before),
        ) {
            Ok(page) => page,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        if let Some(group_id) = self.direct_group_id.clone() {
            if let Ok(provider) =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
            {
                if let Ok(commits) =
                    auth_api::list_commits(&self.server_url, &self.access_token, &conversation_id)
                {
                    for commit in &commits {
                        if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                            let _ = crate::mls_session::apply_commit(
                                &provider,
                                &group_id,
                                &commit_bytes,
                            );
                        }
                    }
                }
                let pairs: Vec<(&str, &str)> = page
                    .iter()
                    .map(|m| (m.id.as_str(), m.ciphertext_b64.as_str()))
                    .collect();
                self.direct_plaintext
                    .extend(decrypt_page(&provider, &group_id, &pairs));
            }
        }
        let added = append_older_page(
            &mut self.direct_messages,
            page,
            |m: &DirectMessageSummary| m.id.as_str(),
        );
        self.history_exhausted = added == 0;
        self.status = if added == 0 {
            "No older messages".to_string()
        } else {
            format!("Loaded {added} older message(s)")
        };
        if added > 0 {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()).ok();
            let ids: Vec<String> = self
                .direct_messages
                .iter()
                .flat_map(|m| m.attachment_ids.iter().cloned())
                .collect();
            let group_id = self.direct_group_id.clone();
            for file_id in ids {
                self.fetch_attachment_image(provider.as_ref(), group_id.as_deref(), &file_id);
            }
            self.load_reactions_for("direct", &conversation_id);
        }
    }

    fn load_older_group_messages(&mut self) {
        let Some(group_id) = self.selected_group_id.clone() else {
            return;
        };
        let Some(before) = oldest_created_ms(&self.group_messages, |m| m.created_at_ms) else {
            return;
        };
        let page = match auth_api::list_group_messages(
            &self.server_url,
            &self.access_token,
            &group_id,
            50,
            Some(before),
        ) {
            Ok(page) => page,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        if let Some(group_mls_id) = self.group_mls_id.clone() {
            if let Ok(provider) =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
            {
                if let Ok(commits) =
                    auth_api::list_group_commits(&self.server_url, &self.access_token, &group_id)
                {
                    for commit in &commits {
                        if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                            let _ = crate::mls_session::apply_commit(
                                &provider,
                                &group_mls_id,
                                &commit_bytes,
                            );
                        }
                    }
                }
                let pairs: Vec<(&str, &str)> = page
                    .iter()
                    .map(|m| (m.id.as_str(), m.ciphertext_b64.as_str()))
                    .collect();
                self.group_plaintext
                    .extend(decrypt_page(&provider, &group_mls_id, &pairs));
            }
        }
        let added = append_older_page(&mut self.group_messages, page, |m: &GroupMessageSummary| {
            m.id.as_str()
        });
        self.history_exhausted = added == 0;
        self.status = if added == 0 {
            "No older messages".to_string()
        } else {
            format!("Loaded {added} older message(s)")
        };
        if added > 0 {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()).ok();
            let ids: Vec<String> = self
                .group_messages
                .iter()
                .flat_map(|m| m.attachment_ids.iter().cloned())
                .collect();
            let mls_id = self.group_mls_id.clone();
            for file_id in ids {
                self.fetch_attachment_image(provider.as_ref(), mls_id.as_deref(), &file_id);
            }
            self.load_reactions_for("group", &group_id);
        }
    }

    /// Prunes expired typing entries and formats the "X is typing..."
    /// line shown above the composer, resolving ids to display names.
    fn typing_summary_line(&mut self) -> Option<String> {
        let now = now_ms();
        self.typing_authors.retain(|_, expires| *expires > now);
        if self.typing_authors.is_empty() {
            return None;
        }
        let mut names: Vec<String> = active_typing_ids(&self.typing_authors, now)
            .into_iter()
            .map(|id| {
                if let Some(member) = self
                    .server_members
                    .iter()
                    .find(|member| member.user_id == id)
                {
                    return member.display_name.clone();
                }
                if self.mode == HomeMode::Direct {
                    if let Some(peer) = &self.selected_peer {
                        if peer.id == id {
                            return peer.display_name.clone();
                        }
                    }
                }
                if self.mode == HomeMode::Groups {
                    if let Some(member) = self
                        .group_members
                        .iter()
                        .find(|member| member.user_id == id)
                    {
                        return member.display_name.clone();
                    }
                }
                id.chars().take(8).collect()
            })
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        format_typing_summary(&names)
    }

    fn typing_line_element(&mut self) -> gpui::AnyElement {
        if let Some(text) = self.typing_summary_line() {
            div()
                .w_full()
                .px_4()
                .py_1()
                .text_xs()
                .text_color(rgba(crate::theme::TEXT_MUTED))
                .child(text)
                .into_any_element()
        } else {
            div().into_any_element()
        }
    }

    pub(crate) fn set_user_status(&mut self, user_id: String, status_text: String) {
        if status_text.is_empty() {
            self.user_statuses.remove(&user_id);
        } else {
            self.user_statuses.insert(user_id, status_text);
        }
    }

    fn is_hovered(&self, message_id: &str) -> bool {
        self.hovered_message.as_deref() == Some(message_id)
    }

    fn can_manage_pins(&self) -> bool {
        self.servers
            .iter()
            .find(|server| Some(&server.id) == self.selected_server_id.as_ref())
            .map(|server| server.role == "owner" || server.role == "admin")
            .unwrap_or(false)
    }

    fn load_context_pins(&mut self, kind: &str) {
        let (context_id, mls_id) = match kind {
            "direct" => (
                self.selected_conversation_id.clone(),
                self.direct_group_id.clone(),
            ),
            _ => (self.selected_group_id.clone(), self.group_mls_id.clone()),
        };
        let Some(context_id) = context_id else {
            self.pinned_messages.clear();
            self.pinned_plaintext.clear();
            return;
        };
        let result = if kind == "direct" {
            auth_api::list_direct_pins(&self.server_url, &self.access_token, &context_id)
        } else {
            auth_api::list_group_pins(&self.server_url, &self.access_token, &context_id)
        };
        match result {
            Ok(pins) => {
                let mut plaintext = std::collections::HashMap::new();
                if let Some(mls_id) = mls_id {
                    if let Ok(provider) = crate::mls_keys::MlsProvider::open(
                        &crate::mls_keys::default_provider_path(),
                    ) {
                        let commits = if kind == "direct" {
                            auth_api::list_commits(
                                &self.server_url,
                                &self.access_token,
                                &context_id,
                            )
                        } else {
                            auth_api::list_group_commits(
                                &self.server_url,
                                &self.access_token,
                                &context_id,
                            )
                        };
                        if let Ok(commits) = commits {
                            for commit in &commits {
                                if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                                    let _ = crate::mls_session::apply_commit(
                                        &provider,
                                        &mls_id,
                                        &commit_bytes,
                                    );
                                }
                            }
                        }
                        for pin in &pins {
                            if let Some(ciphertext_b64) = &pin.ciphertext_b64 {
                                if let Ok(bytes) = STANDARD.decode(ciphertext_b64) {
                                    if let Ok(decrypted) = crate::mls_session::decrypt_direct(
                                        &provider, &mls_id, &bytes,
                                    ) {
                                        plaintext.insert(
                                            pin.message_id.clone(),
                                            String::from_utf8_lossy(&decrypted).into_owned(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                self.pinned_messages = pins;
                self.pinned_plaintext = plaintext;
            }
            Err(error) => self.status = error,
        }
    }

    fn toggle_context_pin(
        &mut self,
        kind: String,
        context_id: String,
        message_id: String,
        cx: &mut Context<Self>,
    ) {
        let is_pinned = self
            .pinned_messages
            .iter()
            .any(|pin| pin.message_id == message_id);
        let result: Result<(), String> = if is_pinned {
            match kind.as_str() {
                "direct" => auth_api::unpin_direct_message(
                    &self.server_url,
                    &self.access_token,
                    &context_id,
                    &message_id,
                ),
                "group" => auth_api::unpin_group_message(
                    &self.server_url,
                    &self.access_token,
                    &context_id,
                    &message_id,
                ),
                _ => {
                    self.unpin_message_action(message_id, cx);
                    return;
                }
            }
        } else {
            match kind.as_str() {
                "direct" => auth_api::pin_direct_message(
                    &self.server_url,
                    &self.access_token,
                    &context_id,
                    &message_id,
                )
                .map(|_| ()),
                "group" => auth_api::pin_group_message(
                    &self.server_url,
                    &self.access_token,
                    &context_id,
                    &message_id,
                )
                .map(|_| ()),
                _ => {
                    self.pin_message_action(message_id, kind, cx);
                    return;
                }
            }
        };
        match result {
            Ok(()) => {
                self.status = if is_pinned {
                    "Message unpinned".to_string()
                } else {
                    "Message pinned".to_string()
                };
                self.load_pins();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_pins(&mut self) {
        match self.mode {
            HomeMode::Direct => {
                self.load_context_pins("direct");
                return;
            }
            HomeMode::Groups => {
                self.load_context_pins("group");
                return;
            }
            HomeMode::Servers => {}
        }
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.pinned_messages.clear();
            self.pinned_plaintext.clear();
            return;
        };
        match auth_api::list_pinned_messages(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(pins) => {
                let mut plaintext = std::collections::HashMap::new();
                if self.selected_server_encrypted() {
                    if let Some(mls_id) = self.channel_mls_id.clone() {
                        if let Ok(provider) = crate::mls_keys::MlsProvider::open(
                            &crate::mls_keys::default_provider_path(),
                        ) {
                            if let Ok(commits) = auth_api::list_channel_commits(
                                &self.server_url,
                                &self.access_token,
                                &server_id,
                                &channel_id,
                            ) {
                                for commit in &commits {
                                    if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                                        let _ = crate::mls_session::apply_commit(
                                            &provider,
                                            &mls_id,
                                            &commit_bytes,
                                        );
                                    }
                                }
                            }
                            for pin in &pins {
                                if let Some(ciphertext_b64) = &pin.ciphertext_b64 {
                                    if let Ok(bytes) = STANDARD.decode(ciphertext_b64) {
                                        if let Ok(decrypted) = crate::mls_session::decrypt_direct(
                                            &provider, &mls_id, &bytes,
                                        ) {
                                            plaintext.insert(
                                                pin.message_id.clone(),
                                                String::from_utf8_lossy(&decrypted).into_owned(),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                self.pinned_messages = pins;
                self.pinned_plaintext = plaintext;
            }
            Err(error) => self.status = error,
        }
    }

    fn pin_message_action(&mut self, message_id: String, kind: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        match auth_api::pin_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &message_id,
            &kind,
        ) {
            Ok(_) => {
                self.status = "Message pinned".to_string();
                self.load_pins();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn unpin_message_action(&mut self, message_id: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        match auth_api::unpin_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &message_id,
        ) {
            Ok(()) => {
                self.status = "Message unpinned".to_string();
                self.load_pins();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn inbox_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut panel = div()
            .id("inbox-panel-scroll")
            .absolute()
            .top(gpui::px(64.0))
            .right(gpui::px(16.0))
            .w(gpui::px(360.0))
            .max_h(gpui::px(520.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_lg()
            .bg(rgba(crate::theme::BG_FLOATING))
            .border_1()
            .border_color(rgba(crate::theme::BORDER))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .pb_2()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("Inbox"),
                    )
                    .child(
                        div()
                            .id("close-inbox")
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.show_inbox = false;
                                cx.notify();
                            }))
                            .child("\u{00d7}"),
                    ),
            );
        let mut any_unread = false;
        for item in &self.direct_conversations {
            let unread = self.unread_for("direct", &item.conversation_id);
            if unread > 0 {
                any_unread = true;
                let conversation = item.clone();
                let peer_id = item.peer_user_id.clone();
                let avatar = if let Some(image) = self
                    .avatar_files
                    .get(&peer_id)
                    .and_then(|fid| self.avatar_images.get(fid))
                {
                    div()
                        .w(gpui::px(32.0))
                        .h(gpui::px(32.0))
                        .rounded_full()
                        .overflow_hidden()
                        .flex_none()
                        .child(
                            gpui::img(gpui::ImageSource::Render(image.clone()))
                                .w(gpui::px(32.0))
                                .h(gpui::px(32.0)),
                        )
                        .into_any_element()
                } else {
                    div()
                        .w(gpui::px(32.0))
                        .h(gpui::px(32.0))
                        .rounded_full()
                        .flex_none()
                        .bg(rgba(author_color(&peer_id)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgba(0xffffffff))
                        .child(
                            div()
                                .text_xs()
                                .child(avatar_initials(&item.peer_display_name)),
                        )
                        .into_any_element()
                };
                panel = panel.child(
                    div()
                        .id(format!("inbox-row-{}", item.conversation_id))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.select_conversation(conversation.clone(), cx)
                        }))
                        .child(avatar)
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .child(item.peer_display_name.clone()),
                        )
                        .child(
                            div()
                                .min_w(gpui::px(18.0))
                                .h(gpui::px(18.0))
                                .px_1()
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(rgba(crate::theme::DANGER))
                                .text_xs()
                                .text_color(rgba(0xffffffff))
                                .child(unread.to_string()),
                        ),
                );
            }
        }
        if !any_unread {
            panel = panel.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .text_center()
                    .child("No mentions or invites here yet."),
            );
        }
        panel.into_any_element()
    }

    fn pinned_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut panel = div()
            .absolute()
            .top(gpui::px(64.0))
            .right(gpui::px(16.0))
            .w(gpui::px(420.0))
            .max_h(gpui::px(520.0))
            .id("pinned-messages-panel")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_lg()
            .bg(rgba(crate::theme::BG_FLOATING))
            .border_1()
            .border_color(rgba(crate::theme::BORDER))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("Pinned Messages"),
                    )
                    .child(
                        div()
                            .id("close-pinned")
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.show_pinned = false;
                                cx.notify();
                            }))
                            .child("\u{00d7}"),
                    ),
            );
        if self.pinned_messages.is_empty() {
            return panel
                .child(
                    div()
                        .text_sm()
                        .text_color(rgba(crate::theme::TEXT_MUTED))
                        .child("No pinned messages yet"),
                )
                .into_any_element();
        }
        let can_manage = self.mode != HomeMode::Servers || self.can_manage_pins();
        for pin in &self.pinned_messages {
            let body_text = pin
                .body
                .clone()
                .or_else(|| self.pinned_plaintext.get(&pin.message_id).cloned())
                .unwrap_or_else(|| "[encrypted message]".to_string());
            let mut row = div()
                .flex()
                .flex_row()
                .gap_3()
                .child(self.avatar_element(&pin.author_id, &pin.author_display_name))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgba(author_color(&pin.author_id)))
                                        .child(pin.author_display_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgba(crate::theme::TEXT_MUTED))
                                        .child(discord_timestamp_label(
                                            pin.message_created_at_ms,
                                            now_ms(),
                                        )),
                                ),
                        )
                        .child(div().child(body_text))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                .child(format!("Pinned by {}", pin.pinned_by_display_name)),
                        ),
                );
            if can_manage {
                let unpin_id = pin.message_id.clone();
                let unpin_kind = pin.kind.clone();
                let unpin_context = match pin.kind.as_str() {
                    "direct" => self.selected_conversation_id.clone().unwrap_or_default(),
                    "group" => self.selected_group_id.clone().unwrap_or_default(),
                    _ => self.selected_channel_id.clone().unwrap_or_default(),
                };
                row = row.child(
                    div()
                        .id(format!("unpin-{}", pin.message_id))
                        .self_start()
                        .px_2()
                        .py_0p5()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(crate::theme::BG_PANEL))
                        .text_xs()
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            if unpin_kind == "direct" || unpin_kind == "group" {
                                screen.toggle_context_pin(
                                    unpin_kind.clone(),
                                    unpin_context.clone(),
                                    unpin_id.clone(),
                                    cx,
                                )
                            } else {
                                screen.unpin_message_action(unpin_id.clone(), cx)
                            }
                        }))
                        .child("Unpin"),
                );
            }
            panel = panel.child(row);
        }
        panel.into_any_element()
    }

    fn begin_forwarding(&mut self, message: ForwardingMessage, cx: &mut Context<Self>) {
        self.forwarding_message = Some(message);
        self.forward_channels.clear();
        for server in self.servers.clone() {
            if let Ok(channels) =
                auth_api::list_channels(&self.server_url, &self.access_token, &server.id)
            {
                self.forward_channels.push((
                    server.id.clone(),
                    server.name.clone(),
                    server.encryption_mode == "encrypted",
                    channels,
                ));
            }
        }
        cx.notify();
    }

    fn forward_to_target(
        &mut self,
        kind: ForwardTargetKind,
        target_id: String,
        target_server_id: Option<String>,
        target_encrypted: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(forward) = self.forwarding_message.clone() else {
            return;
        };
        let encrypted_target = match kind {
            ForwardTargetKind::Channel => target_encrypted,
            ForwardTargetKind::Direct | ForwardTargetKind::Group => true,
        };
        let keys_needed = forward.source_group_id.is_some() || encrypted_target;
        let provider = if keys_needed {
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => Some(provider),
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let signer = if keys_needed {
            let Some(keys) = self.device_keys_or_status() else {
                cx.notify();
                return;
            };
            match crate::mls_keys::credential_and_signer(
                provider.as_ref().unwrap(),
                &self.current_user_id,
                &keys,
            ) {
                Ok((_credential, signer)) => Some(signer),
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let target_mls_id = if encrypted_target {
            match crate::mls_session::load_group_map(&crate::mls_session::group_map_path())
                .get(&target_id)
                .cloned()
            {
                Some(mls_id) => Some(mls_id),
                None => {
                    self.status = "You have not joined that conversation yet".to_string();
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };

        // Re-upload each attachment into the target context (decrypting
        // from the source group and re-encrypting for the target group
        // when either side is encrypted).
        let body_ciphertext: Option<Vec<u8>> = if encrypted_target {
            match crate::mls_session::encrypt_direct(
                provider.as_ref().unwrap(),
                target_mls_id.as_deref().unwrap(),
                signer.as_ref().unwrap(),
                forward.body.as_bytes(),
            ) {
                Ok(ciphertext) => Some(ciphertext),
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let mut new_attachment_ids: Vec<String> = Vec::new();
        for file_id in &forward.attachment_ids {
            match self.forward_one_attachment(
                file_id,
                &forward,
                kind,
                &target_id,
                target_server_id.as_deref(),
                provider.as_ref(),
                signer.as_ref(),
                target_mls_id.as_deref(),
            ) {
                Ok(new_id) => new_attachment_ids.push(new_id),
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            }
        }

        let result = match kind {
            ForwardTargetKind::Direct => auth_api::send_direct_message_with_attachments(
                &self.server_url,
                &self.access_token,
                &target_id,
                body_ciphertext.as_deref().unwrap_or(&[]),
                &new_attachment_ids,
                None,
            )
            .map(|_| ()),
            ForwardTargetKind::Group => auth_api::send_group_message_with_attachments(
                &self.server_url,
                &self.access_token,
                &target_id,
                body_ciphertext.as_deref().unwrap_or(&[]),
                &new_attachment_ids,
                None,
            )
            .map(|_| ()),
            ForwardTargetKind::Channel => {
                let server_id = target_server_id.clone().unwrap_or_default();
                if encrypted_target {
                    auth_api::send_encrypted_channel_message_with_attachments(
                        &self.server_url,
                        &self.access_token,
                        &server_id,
                        &target_id,
                        body_ciphertext.as_deref().unwrap_or(&[]),
                        &new_attachment_ids,
                        None,
                    )
                    .map(|_| ())
                } else {
                    auth_api::send_message_with_attachments(
                        &self.server_url,
                        &self.access_token,
                        &server_id,
                        &target_id,
                        &forward.body,
                        &new_attachment_ids,
                        None,
                    )
                    .map(|_| ())
                }
            }
        };
        match result {
            Ok(()) => {
                self.forwarding_message = None;
                self.status = "Message forwarded".to_string();
                match kind {
                    ForwardTargetKind::Direct => {
                        if self.selected_conversation_id.as_deref() == Some(target_id.as_str()) {
                            self.load_direct_messages();
                        }
                    }
                    ForwardTargetKind::Group => {
                        if self.selected_group_id.as_deref() == Some(target_id.as_str()) {
                            self.load_group_messages();
                        }
                    }
                    ForwardTargetKind::Channel => {
                        if self.selected_channel_id.as_deref() == Some(target_id.as_str()) {
                            self.load_messages();
                        }
                    }
                }
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn forward_one_attachment(
        &self,
        file_id: &str,
        forward: &ForwardingMessage,
        kind: ForwardTargetKind,
        target_id: &str,
        target_server_id: Option<&str>,
        provider: Option<&crate::mls_keys::MlsProvider>,
        signer: Option<&openmls_basic_credential::SignatureKeyPair>,
        target_mls_id: Option<&str>,
    ) -> Result<String, String> {
        let response = auth_api::download_url(&self.server_url, &self.access_token, file_id)?;
        let filename = attachment_download_name(&response.download_url, file_id);
        let bytes = auth_api::download_bytes(&response.download_url)?;
        let plain = match &forward.source_group_id {
            Some(source_group) => crate::mls_session::decrypt_file(
                provider.expect("provider for encrypted source"),
                source_group,
                &bytes,
            )?,
            None => bytes,
        };
        let encrypted_target = target_mls_id.is_some();
        let (upload_bytes, content_type) = if encrypted_target {
            let encrypted = crate::mls_session::encrypt_file(
                provider.expect("provider for encrypted target"),
                target_mls_id.unwrap(),
                signer.expect("signer for encrypted target"),
                &plain,
            )?;
            (encrypted, "application/octet-stream".to_string())
        } else {
            (plain, guess_content_type(&filename).to_string())
        };
        let completed = match kind {
            ForwardTargetKind::Direct => {
                let presigned = auth_api::presign_direct_attachment(
                    &self.server_url,
                    &self.access_token,
                    target_id,
                    &filename,
                    &content_type,
                    upload_bytes.len() as i64,
                )?;
                auth_api::upload_presigned(&presigned.upload_url, &content_type, &upload_bytes)?;
                auth_api::complete_direct_attachment(
                    &self.server_url,
                    &self.access_token,
                    target_id,
                    &presigned.file_id,
                    None,
                )?
            }
            ForwardTargetKind::Group => {
                let presigned = auth_api::presign_group_attachment(
                    &self.server_url,
                    &self.access_token,
                    target_id,
                    &filename,
                    &content_type,
                    upload_bytes.len() as i64,
                )?;
                auth_api::upload_presigned(&presigned.upload_url, &content_type, &upload_bytes)?;
                auth_api::complete_group_attachment(
                    &self.server_url,
                    &self.access_token,
                    target_id,
                    &presigned.file_id,
                    None,
                )?
            }
            ForwardTargetKind::Channel => {
                let server_id = target_server_id.unwrap_or_default();
                let presigned = auth_api::presign_attachment(
                    &self.server_url,
                    &self.access_token,
                    server_id,
                    target_id,
                    &filename,
                    &content_type,
                    upload_bytes.len() as i64,
                )?;
                auth_api::upload_presigned(&presigned.upload_url, &content_type, &upload_bytes)?;
                auth_api::complete_attachment(
                    &self.server_url,
                    &self.access_token,
                    server_id,
                    target_id,
                    &presigned.file_id,
                    None,
                )?
            }
        };
        Ok(completed.id)
    }

    fn forward_picker(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.forwarding_message.is_none() {
            return div().into_any_element();
        }
        let mut panel = div()
            .w_full()
            .px_4()
            .py_2()
            .flex()
            .flex_col()
            .gap_1()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_b_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Forward message to:"),
            );
        for target in forward_targets(
            &self.direct_conversations,
            &self.groups,
            &self.forward_channels,
        ) {
            let kind = target.kind;
            let target_id = target.id.clone();
            let target_server_id = target.server_id.clone();
            let target_encrypted = target.encrypted;
            panel = panel.child(
                div()
                    .id(format!("forward-target-{}", target.id))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .text_sm()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.forward_to_target(
                            kind,
                            target_id.clone(),
                            target_server_id.clone(),
                            target_encrypted,
                            cx,
                        )
                    }))
                    .child(target.label.clone()),
            );
        }
        panel
            .child(
                div()
                    .id("cancel-forward")
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .text_sm()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.forwarding_message = None;
                        cx.notify();
                    }))
                    .child("Cancel"),
            )
            .into_any_element()
    }

    fn backfill_search_action(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        match auth_api::backfill_search_index(&self.server_url, &self.access_token, &server_id) {
            Ok(summary) => {
                self.status = format!("Indexed {} message(s)", summary.indexed);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_invites(&mut self) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.invites.clear();
            return;
        };
        if let Ok(invites) =
            auth_api::list_invites(&self.server_url, &self.access_token, &server_id)
        {
            self.invites = invites;
        } else {
            self.invites.clear();
        }
    }

    fn revoke_invite_action(&mut self, invite_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::revoke_invite(&self.server_url, &self.access_token, &server_id, &invite_id)
        {
            Ok(()) => {
                self.status = "Invite revoked".to_string();
                self.load_invites();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn rebuild_encrypted_polls(&mut self) {
        self.polls_by_message = build_encrypted_polls(
            &self.encrypted_messages,
            &self.encrypted_plaintext,
            &self.current_user_id,
        );
    }

    fn open_profile(&mut self, member: MemberSummary, cx: &mut Context<Self>) {
        if let Some(file_id) = &member.avatar_file_id {
            self.avatar_files
                .insert(member.user_id.clone(), file_id.clone());
            let file_id = file_id.clone();
            self.fetch_avatar_image(&file_id);
        }
        self.profile_user = Some(member);
        cx.notify();
    }

    fn message_profile_user(&mut self, cx: &mut Context<Self>) {
        let Some(member) = self.profile_user.take() else {
            return;
        };
        let summary = member_to_user_summary(&member);
        self.enter_direct_mode(cx);
        self.select_peer(summary, cx);
    }

    fn server_tools_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut panel_content = div().flex().flex_col().gap_2();
        if self.server_settings_tab == 0 {
            panel_content = panel_content
                .child(labelled_field(
                    "New server name",
                    self.server_name_input.clone(),
                ))
                .child(
                    div()
                        .id("rename-server")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.rename_selected_server(cx)))
                        .child("Rename server"),
                )
                .child(
                    div()
                        .id("delete-server")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(crate::theme::DANGER))
                        .on_click(cx.listener(|screen, _, _, cx| screen.delete_selected_server(cx)))
                        .child("Delete server"),
                )
                .child(labelled_field(
                    "Server icon file path",
                    self.server_icon_path_input.clone(),
                ))
                .child(
                    div()
                        .id("upload-server-icon")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.upload_server_icon(cx)))
                        .child("Upload server icon"),
                )
                .child(labelled_field(
                    "New channel name",
                    self.rename_channel_input.clone(),
                ))
                .child(
                    div()
                        .id("rename-channel")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(
                            cx.listener(|screen, _, _, cx| screen.rename_selected_channel(cx)),
                        )
                        .child("Rename selected channel"),
                )
                .child(
                    div()
                        .id("delete-channel")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(crate::theme::DANGER))
                        .on_click(
                            cx.listener(|screen, _, _, cx| screen.delete_selected_channel(cx)),
                        )
                        .child("Delete selected channel"),
                )
                .child(labelled_field(
                    "Channel topic (empty clears)",
                    self.channel_topic_input.clone(),
                ))
                .child(
                    div()
                        .id("set-channel-topic")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(
                            cx.listener(|screen, _, _, cx| screen.set_selected_channel_topic(cx)),
                        )
                        .child("Set channel topic"),
                )
                .child(labelled_field(
                    "Slowmode (seconds, 0 = off)",
                    self.slowmode_input.clone(),
                ))
                .child(
                    div()
                        .id("set-slowmode")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(
                            cx.listener(|screen, _, _, cx| {
                                screen.set_selected_channel_slowmode(cx)
                            }),
                        )
                        .child("Set slowmode"),
                )
                .child(
                    div()
                        .id("toggle-channel-lock")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(
                            cx.listener(|screen, _, _, cx| screen.toggle_selected_channel_lock(cx)),
                        )
                        .child(if self.selected_channel_locked() {
                            "Unlock channel"
                        } else {
                            "Lock channel"
                        }),
                )
                .child(labelled_field(
                    "Grant access",
                    self.channel_member_input.clone(),
                ))
                .child(
                    div()
                        .id("grant-channel-access")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.grant_channel_access(cx)))
                        .child("Grant access to selected channel"),
                )
                .child(
                    div()
                        .id("backfill-search")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.backfill_search_action(cx)))
                        .child("Rebuild search index"),
                );
        }
        if self.server_settings_tab == 1 {
            for member in &self.channel_members {
                let member_user_id = member.user_id.clone();
                let mut member_row = div().flex().flex_row().items_center().gap_2().child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(rgba(0xa6adc8ff))
                        .child(format!("{} ({})", member.display_name, member.username)),
                );
                if self.can_manage_pins() {
                    member_row = member_row.child(
                        div()
                            .id(format!("remove-channel-member-{}", member.user_id))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::DANGER))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.revoke_channel_access_action(member_user_id.clone(), cx)
                            }))
                            .child("Revoke"),
                    );
                }
                panel_content = panel_content.child(member_row);
            }
            panel_content = panel_content.child(labelled_field(
                "Rename role to",
                self.rename_role_input.clone(),
            ));
            for role in &self.roles {
                let rename_role_id = role.id.clone();
                let delete_role_id = role.id.clone();
                let role_permissions = role.permissions;
                let mut role_row =
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().text_sm().text_color(rgba(0xa6adc8ff)).child(
                            format!(
                                "@{} \u{00b7} {} \u{00b7} {}",
                                role.name,
                                role.id.chars().take(8).collect::<String>(),
                                role.permissions
                            ),
                        ))
                        .child(
                            div()
                                .id(format!("rename-role-{}", role.id))
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(0xffffff22))
                                .text_xs()
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    screen.rename_role_action(
                                        rename_role_id.clone(),
                                        role_permissions,
                                        cx,
                                    )
                                }))
                                .child("Rename"),
                        );
                if !role.is_default {
                    role_row = role_row.child(
                        div()
                            .id(format!("delete-role-{}", role.id))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::DANGER))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.delete_role_action(delete_role_id.clone(), cx)
                            }))
                            .child("Delete"),
                    );
                }
                panel_content = panel_content.child(role_row);
            }
            panel_content = panel_content
                .child(labelled_field(
                    "Role color hex (optional)",
                    self.role_color_input.clone(),
                ))
                .child(labelled_field("Role name", self.role_name_input.clone()))
                .child(
                    div()
                        .id("create-role-member")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.create_role_with_permissions(
                                discord_core::servers::PERM_VIEW_CHANNELS
                                    | discord_core::servers::PERM_SEND_MESSAGES,
                                cx,
                            )
                        }))
                        .child("Create member role"),
                )
                .child(
                    div()
                        .id("create-role-moderator")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.create_role_with_permissions(
                                discord_core::servers::PERM_VIEW_CHANNELS
                                    | discord_core::servers::PERM_SEND_MESSAGES
                                    | discord_core::servers::PERM_MANAGE_CHANNELS
                                    | discord_core::servers::PERM_KICK_MEMBERS
                                    | discord_core::servers::PERM_BAN_MEMBERS
                                    | discord_core::servers::PERM_MODERATE_MEMBERS
                                    | discord_core::servers::PERM_MANAGE_MESSAGES,
                                cx,
                            )
                        }))
                        .child("Create moderator role"),
                )
                .child(labelled_field("Role ID", self.role_id_input.clone()))
                .child(
                    div()
                        .id("assign-role")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.assign_role_to_member(cx)))
                        .child("Assign role to member (user ID above)"),
                )
                .child(
                    div()
                        .id("remove-role-member")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(
                            cx.listener(|screen, _, _, cx| {
                                screen.remove_role_from_member_action(cx)
                            }),
                        )
                        .child("Remove role from member"),
                )
                .child(
                    div()
                        .id("grant-role-channel")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.grant_role_to_channel(cx)))
                        .child("Grant role to selected channel"),
                )
                .child(
                    div()
                        .id("revoke-role-channel")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(crate::theme::DANGER))
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.revoke_role_from_channel_action(cx)
                        }))
                        .child("Revoke role from selected channel"),
                );
        }
        if self.server_settings_tab == 2 {
            panel_content = panel_content.child(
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
                let copy_code = code.clone();
                panel_content = panel_content.child(
                    div()
                        .id("copy-invite-code")
                        .text_sm()
                        .text_color(rgba(0xffcc66ff))
                        .cursor_pointer()
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.copy_message_text(copy_code.clone(), cx)
                        }))
                        .child(code.clone()),
                );
            }
            for invite in &self.invites {
                let invite_id = invite.id.clone();
                let max_label = invite
                    .max_uses
                    .map(|uses| format!("/{uses}"))
                    .unwrap_or_else(|| "/\u{221e}".to_string());
                let expiry_label = match invite.expires_at_ms {
                    Some(expires) => format!(" \u{00b7} expires {}", format_time_ms(expires)),
                    None => String::new(),
                };
                let mut invite_row = div().flex().flex_row().items_center().gap_2().child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(rgba(if invite.revoked {
                            crate::theme::TEXT_MUTED
                        } else {
                            0xa6adc8ff
                        }))
                        .child(format!(
                            "Invite \u{00b7} {} used{max_label}{expiry_label}{}",
                            invite.used_count,
                            if invite.revoked {
                                " \u{00b7} revoked"
                            } else {
                                ""
                            }
                        )),
                );
                if !invite.revoked {
                    invite_row = invite_row.child(
                        div()
                            .id(format!("revoke-invite-{}", invite.id))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::DANGER))
                            .text_xs()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.revoke_invite_action(invite_id.clone(), cx)
                            }))
                            .child("Revoke"),
                    );
                }
                panel_content = panel_content.child(invite_row);
            }
            panel_content = panel_content
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgba(crate::theme::TEXT_SECONDARY))
                        .child("Webhooks"),
                )
                .child(labelled_field(
                    "Webhook name",
                    self.webhook_name_input.clone(),
                ))
                .child(
                    div()
                        .id("create-webhook")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(|screen, _, _, cx| screen.create_webhook_action(cx)))
                        .child("Create webhook in selected channel"),
                );
            if let Some(token) = &self.webhook_token {
                let copy_token = token.clone();
                panel_content = panel_content.child(
                    div()
                        .id("copy-webhook-token")
                        .text_sm()
                        .text_color(rgba(0xffcc66ff))
                        .cursor_pointer()
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.copy_message_text(copy_token.clone(), cx)
                        }))
                        .child(token.clone()),
                );
            }
            for webhook in &self.webhooks {
                let delete_id = webhook.id.clone();
                panel_content = panel_content.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().text_sm().child(webhook.name.clone()))
                        .child(
                            div()
                                .id(format!("delete-webhook-{}", webhook.id))
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::DANGER))
                                .text_xs()
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    screen.delete_webhook_action(delete_id.clone(), cx)
                                }))
                                .child("Delete"),
                        ),
                );
            }
        }
        if self.server_settings_tab == 3 {
            if !self.ban_entries.is_empty() {
                panel_content = panel_content.child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgba(crate::theme::TEXT_SECONDARY))
                        .child("Banned members"),
                );
                for ban in &self.ban_entries {
                    let unban_id = ban.user_id.clone();
                    panel_content = panel_content.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().text_sm().child(format!(
                                "{} (@{}){}",
                                ban.display_name,
                                ban.username,
                                if ban.reason.is_empty() {
                                    String::new()
                                } else {
                                    format!(" \u{00b7} {}", ban.reason)
                                }
                            )))
                            .child(
                                div()
                                    .id(format!("unban-{}", ban.user_id))
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(rgba(0xffffff22))
                                    .text_xs()
                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                        screen.unban_member_action(unban_id.clone(), cx)
                                    }))
                                    .child("Unban"),
                            ),
                    );
                }
            }
            if !self.audit_entries.is_empty() {
                panel_content = panel_content.child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgba(crate::theme::TEXT_SECONDARY))
                        .child("Recent activity"),
                );
                for entry in &self.audit_entries {
                    panel_content = panel_content.child(
                        div()
                            .text_xs()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .child(format!(
                                "{} \u{00b7} {} \u{00b7} {}",
                                format_time_ms(entry.created_at_ms),
                                entry.actor_display_name,
                                entry.action
                            )),
                    );
                }
            }
        }
        if self.server_settings_tab == 0 {
            panel_content = panel_content.child(labelled_field(
                "Rename category to",
                self.rename_category_input.clone(),
            ));
            for category in &self.categories {
                let move_category_id = category.id.clone();
                let rename_category_id = category.id.clone();
                let delete_category_id = category.id.clone();
                panel_content = panel_content.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .id(format!("move-category-{}", category.id))
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(rgba(0xffffff22))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    screen.assign_selected_channel_category(
                                        Some(move_category_id.clone()),
                                        cx,
                                    )
                                }))
                                .child(category_move_label(Some(&category.name))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(
                                    div()
                                        .id(format!("rename-category-{}", category.id))
                                        .px_2()
                                        .py_0p5()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(rgba(0xffffff22))
                                        .text_xs()
                                        .on_click(cx.listener(move |screen, _, _, cx| {
                                            screen.rename_category_action(
                                                rename_category_id.clone(),
                                                cx,
                                            )
                                        }))
                                        .child("Rename"),
                                )
                                .child(
                                    div()
                                        .id(format!("delete-category-{}", category.id))
                                        .px_2()
                                        .py_0p5()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(rgba(crate::theme::DANGER))
                                        .text_xs()
                                        .on_click(cx.listener(move |screen, _, _, cx| {
                                            screen.delete_category_action(
                                                delete_category_id.clone(),
                                                cx,
                                            )
                                        }))
                                        .child("Delete"),
                                ),
                        ),
                );
            }
            panel_content = panel_content.child(
                div()
                    .id("move-category-none")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.assign_selected_channel_category(None, cx)
                    }))
                    .child(category_move_label(None)),
            );
        }
        panel_content
    }

    fn server_tools_overlay(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .absolute()
            .top(gpui::px(0.0))
            .right(gpui::px(0.0))
            .bottom(gpui::px(0.0))
            .left(gpui::px(0.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000066))
            .child(
                div()
                    .w(gpui::px(880.0))
                    .h(gpui::px(620.0))
                    .flex()
                    .flex_row()
                    .rounded_lg()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .border_1()
                    .border_color(rgba(crate::theme::BORDER))
                    .child(
                        div()
                            .w(gpui::px(224.0))
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_3()
                            .border_r_1()
                            .border_color(rgba(crate::theme::BORDER))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgba(crate::theme::TEXT_SECONDARY))
                                    .child("SERVER SETTINGS"),
                            )
                            .child(
                                div()
                                    .id("server-tools-tab-overview")
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.server_settings_tab == 0 {
                                        rgba(crate::theme::ACCENT)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.server_settings_tab = 0;
                                        cx.notify();
                                    }))
                                    .child("Overview"),
                            )
                            .child(
                                div()
                                    .id("server-tools-tab-roles")
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.server_settings_tab == 1 {
                                        rgba(crate::theme::ACCENT)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.server_settings_tab = 1;
                                        cx.notify();
                                    }))
                                    .child("Roles & Members"),
                            )
                            .child(
                                div()
                                    .id("server-tools-tab-invites")
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.server_settings_tab == 2 {
                                        rgba(crate::theme::ACCENT)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.server_settings_tab = 2;
                                        cx.notify();
                                    }))
                                    .child("Invites & Webhooks"),
                            )
                            .child(
                                div()
                                    .id("server-tools-tab-safety")
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.server_settings_tab == 3 {
                                        rgba(crate::theme::ACCENT)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.server_settings_tab = 3;
                                        cx.notify();
                                    }))
                                    .child("Safety & Audit"),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("close-server-tools")
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(rgba(crate::theme::BG_RAISED))
                                    .text_center()
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.show_server_tools = false;
                                        cx.notify();
                                    }))
                                    .child("Close"),
                            ),
                    )
                    .child(
                        div()
                            .id("server-tools-scroll")
                            .flex_1()
                            .h_full()
                            .overflow_y_scroll()
                            .p_3()
                            .child(self.server_tools_content(cx)),
                    ),
            )
    }

    fn creation_modal(
        &self,
        cx: &mut Context<Self>,
        title: &str,
        close_id: &'static str,
        kind: u8,
        content: gpui::Div,
    ) -> gpui::Div {
        div()
            .absolute()
            .top(gpui::px(0.0))
            .right(gpui::px(0.0))
            .bottom(gpui::px(0.0))
            .left(gpui::px(0.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000066))
            .child(
                div()
                    .w(gpui::px(440.0))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .rounded_lg()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .border_1()
                    .border_color(rgba(crate::theme::BORDER))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(title.to_string()),
                            )
                            .child(
                                div()
                                    .id(close_id)
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                        match kind {
                                            0 => {
                                                screen.show_new_server = false;
                                                screen.show_join = false;
                                            }
                                            1 => {
                                                screen.show_new_channel = false;
                                                screen.new_channel_category_id = None;
                                            }
                                            2 => screen.show_new_category = false,
                                            _ => screen.show_new_thread = false,
                                        }
                                        cx.notify();
                                    }))
                                    .child("\u{00d7}"),
                            ),
                    )
                    .child(content),
            )
    }

    fn modal_button_row(
        &self,
        cx: &mut Context<Self>,
        cancel_id: &'static str,
        create_id: &'static str,
        create_label: &str,
        kind: u8,
    ) -> gpui::Div {
        let create_label = create_label.to_string();
        div()
            .flex()
            .flex_row()
            .justify_end()
            .gap_2()
            .pt_2()
            .child(
                div()
                    .id(cancel_id)
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_RAISED))
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        match kind {
                            0 => {
                                screen.show_new_server = false;
                                screen.show_join = false;
                            }
                            1 => {
                                screen.show_new_channel = false;
                                screen.new_channel_category_id = None;
                            }
                            2 => screen.show_new_category = false,
                            _ => screen.show_new_thread = false,
                        }
                        cx.notify();
                    }))
                    .child("Cancel"),
            )
            .child(
                div()
                    .id(create_id)
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::ACCENT))
                    .on_click(cx.listener(move |screen, _, _, cx| match kind {
                        0 if screen.show_new_server => screen.create_server(cx),
                        0 => screen.join_server(cx),
                        1 => screen.create_channel(cx),
                        2 => screen.create_category(cx),
                        _ => screen.create_thread(cx),
                    }))
                    .child(create_label),
            )
    }

    fn server_creation_modal(&self, cx: &mut Context<Self>) -> gpui::Div {
        if self.show_new_server {
            let content = div()
                .flex()
                .flex_col()
                .gap_3()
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
                        .id("show-join-server")
                        .text_sm()
                        .text_color(rgba(crate::theme::ACCENT))
                        .cursor_pointer()
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_new_server = false;
                            screen.show_join = true;
                            cx.notify();
                        }))
                        .child("Join with an invite code instead"),
                )
                .child(self.modal_button_row(
                    cx,
                    "cancel-server-creation",
                    "create-server",
                    "Create server",
                    0,
                ));
            self.creation_modal(
                cx,
                "Create your server",
                "close-server-creation",
                0,
                content,
            )
        } else if self.show_join {
            let content = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(labelled_field("Invite code", self.join_code_input.clone()))
                .child(
                    div()
                        .id("show-create-server")
                        .text_sm()
                        .text_color(rgba(crate::theme::ACCENT))
                        .cursor_pointer()
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_join = false;
                            screen.show_new_server = true;
                            cx.notify();
                        }))
                        .child("Create your own server instead"),
                )
                .child(self.modal_button_row(
                    cx,
                    "cancel-join-server",
                    "join-server",
                    "Join server",
                    0,
                ));
            self.creation_modal(cx, "Join a server", "close-join-server", 0, content)
        } else {
            div()
        }
    }

    fn new_channel_modal(&self, cx: &mut Context<Self>) -> gpui::Div {
        let content = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(labelled_field("Name", self.new_channel_name.clone()))
            .child(labelled_field(
                "Slowmode seconds (optional)",
                self.create_slowmode_input.clone(),
            ))
            .child(
                div()
                    .id("toggle-private-channel")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.private_channel = !screen.private_channel;
                        cx.notify();
                    }))
                    .child(if self.private_channel {
                        "Private: On"
                    } else {
                        "Private: Off"
                    }),
            )
            .child(
                div()
                    .id("toggle-forum-channel")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.forum_channel = !screen.forum_channel;
                        cx.notify();
                    }))
                    .child(if self.forum_channel {
                        "Forum: On"
                    } else {
                        "Forum: Off"
                    }),
            )
            .child(self.modal_button_row(
                cx,
                "cancel-channel-creation",
                "create-channel",
                "Create channel",
                1,
            ));
        self.creation_modal(cx, "Create channel", "close-channel-creation", 1, content)
    }

    fn new_category_modal(&self, cx: &mut Context<Self>) -> gpui::Div {
        let content = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(labelled_field("Name", self.new_category_name.clone()))
            .child(self.modal_button_row(
                cx,
                "cancel-category-creation",
                "create-category",
                "Create category",
                2,
            ));
        self.creation_modal(cx, "Create category", "close-category-creation", 2, content)
    }

    fn new_thread_modal(&self, cx: &mut Context<Self>) -> gpui::Div {
        let content = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(labelled_field(
                "Thread title",
                self.thread_title_input.clone(),
            ))
            .child(self.modal_button_row(
                cx,
                "cancel-thread-creation",
                "create-thread",
                "Create thread",
                3,
            ));
        self.creation_modal(cx, "Create thread", "close-thread-creation", 3, content)
    }

    fn server_menu_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut panel = div()
            .absolute()
            .top(gpui::px(56.0))
            .left(gpui::px(84.0))
            .w(gpui::px(240.0))
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded_lg()
            .bg(rgba(crate::theme::BG_PANEL))
            .border_1()
            .border_color(rgba(crate::theme::BORDER));
        let items: [(&'static str, &'static str, u8); 5] = [
            ("server-menu-create-channel", "Create channel", 1),
            ("server-menu-create-category", "Create category", 2),
            ("server-menu-new-thread", "Create thread", 3),
            ("server-menu-search", "Search messages", 4),
            ("server-menu-settings", "Server settings", 5),
        ];
        for (id, label, action) in items {
            panel = panel.child(
                div()
                    .id(id)
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.show_server_menu = false;
                        match action {
                            1 => {
                                screen.show_new_channel = true;
                                screen.new_channel_category_id = None;
                            }
                            2 => screen.show_new_category = true,
                            3 => screen.show_new_thread = true,
                            4 => screen.show_search = !screen.show_search,
                            _ => screen.show_server_tools = true,
                        }
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        panel
    }

    fn user_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let display_name = self
            .current_user_summary
            .as_ref()
            .map(|user| user.display_name.clone())
            .unwrap_or_else(|| "You".to_string());
        let username = self
            .current_user_summary
            .as_ref()
            .map(|user| user.username.clone())
            .unwrap_or_default();
        let status_line = self
            .user_statuses
            .get(&self.current_user_id)
            .filter(|status| !status.is_empty())
            .cloned()
            .or_else(|| {
                self.server_members
                    .iter()
                    .find(|member| member.user_id == self.current_user_id)
                    .map(|member| member.status_text.clone())
                    .filter(|status| !status.is_empty())
            })
            .unwrap_or_else(|| format!("@{username}"));
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_2()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_t_1()
            .border_color(rgba(crate::theme::BORDER))
            .child(
                div()
                    .id("open-own-profile")
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .on_click(cx.listener(|screen, _, _, cx| {
                        if let Some(member) = screen
                            .server_members
                            .iter()
                            .find(|m| m.user_id == screen.current_user_id)
                            .cloned()
                        {
                            screen.open_profile(member, cx);
                        }
                    }))
                    .child(self.avatar_element(&self.current_user_id, &display_name))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(display_name),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .child(status_line),
                            ),
                    ),
            )
            .child(
                div()
                    .id("user-panel-mic")
                    .tooltip({
                        let label: String = if self.voice_mic_on {
                            "Mute".to_string()
                        } else {
                            "Unmute".to_string()
                        };
                        move |_window, cx| {
                            let label = label.clone();
                            cx.new(move |_| TooltipText(label)).into()
                        }
                    })
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.voice_mic_on = !screen.voice_mic_on;
                        if let Some(client) = &screen.voice_client {
                            client.set_mic_muted(!screen.voice_mic_on);
                            screen.status = if screen.voice_mic_on {
                                "Microphone unmuted".to_string()
                            } else {
                                "Microphone muted".to_string()
                            };
                        } else {
                            screen.status = "Microphone applies on next join".to_string();
                        }
                        cx.notify();
                    }))
                    .child(app_icon("mic", 18.0)),
            )
            .child(
                div()
                    .id("user-panel-notifications")
                    .tooltip({
                        let label: String = match self.notifications_mode {
                            crate::client_notifications::NotificationsMode::All => {
                                "Notifications: All".to_string()
                            }
                            crate::client_notifications::NotificationsMode::Mentions => {
                                "Notifications: Mentions".to_string()
                            }
                            crate::client_notifications::NotificationsMode::Off => {
                                "Notifications: Off".to_string()
                            }
                        };
                        move |_window, cx| {
                            let label = label.clone();
                            cx.new(move |_| TooltipText(label)).into()
                        }
                    })
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.notifications_mode = screen.notifications_mode.next();
                        crate::client_notifications::save_notifications_mode(
                            screen.notifications_mode,
                        );
                        cx.notify();
                    }))
                    .child(app_icon("bell", 18.0)),
            )
            .child(
                div()
                    .id("user-panel-settings")
                    .tooltip({
                        let label: String = "User Settings".to_string();
                        move |_window, cx| {
                            let label = label.clone();
                            cx.new(move |_| TooltipText(label)).into()
                        }
                    })
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_PANEL))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        if let Some(member) = screen
                            .server_members
                            .iter()
                            .find(|m| m.user_id == screen.current_user_id)
                            .cloned()
                        {
                            screen.open_profile(member, cx);
                        }
                    }))
                    .child(app_icon("gear", 18.0)),
            )
    }

    fn profile_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut panel = div()
            .absolute()
            .top(gpui::px(12.0))
            .right(gpui::px(12.0))
            .w(gpui::px(264.0))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_lg()
            .bg(rgba(crate::theme::BG_FLOATING))
            .border_1()
            .border_color(rgba(crate::theme::BORDER))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("Profile"),
                    )
                    .child(
                        div()
                            .id("profile-close")
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.profile_user = None;
                                cx.notify();
                            }))
                            .child("\u{00d7}"),
                    ),
            );
        let Some(member) = self.profile_user.clone() else {
            return panel;
        };
        let is_me = member.user_id == self.current_user_id;
        let is_blocked = self.blocked_users.contains(&member.user_id);
        panel = panel
            .child(self.avatar_element(&member.user_id, &member.display_name))
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(member.display_name.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .child(format!("@{}", member.username)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_SECONDARY))
                    .child(format!("Role: {}", member.role)),
            );
        if !member.status_text.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_SECONDARY))
                    .child(member.status_text.clone()),
            );
        }
        if !is_me {
            let message_id = member.user_id.clone();
            panel = panel.child(
                div()
                    .id(format!("profile-message-{message_id}"))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::ACCENT))
                    .text_center()
                    .on_click(cx.listener(|screen, _, _, cx| screen.message_profile_user(cx)))
                    .child("Message"),
            );
            let block_id = member.user_id.clone();
            panel = panel.child(
                div()
                    .id(format!("profile-block-{block_id}"))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_RAISED))
                    .text_center()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.toggle_block_user(block_id.clone(), cx)
                    }))
                    .child(if is_blocked { "Unblock" } else { "Block" }),
            );
        }
        panel
    }

    fn load_saved_messages(&mut self) {
        if let Ok(saved) = auth_api::list_saved_messages(&self.server_url, &self.access_token) {
            self.saved_messages = saved;
        }
    }

    fn is_saved_message(&self, kind: &str, context_id: &str, message_id: &str) -> bool {
        self.saved_messages.iter().any(|entry| {
            entry.kind == kind && entry.context_id == context_id && entry.message_id == message_id
        })
    }

    fn toggle_saved_message(
        &mut self,
        kind: String,
        context_id: String,
        message_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.is_saved_message(&kind, &context_id, &message_id) {
            match auth_api::remove_saved_message(
                &self.server_url,
                &self.access_token,
                &kind,
                &context_id,
                &message_id,
            ) {
                Ok(()) => {
                    self.saved_messages.retain(|entry| {
                        !(entry.kind == kind
                            && entry.context_id == context_id
                            && entry.message_id == message_id)
                    });
                    self.status = "Removed from saved".to_string();
                }
                Err(error) => self.status = error,
            }
        } else {
            match auth_api::save_message(
                &self.server_url,
                &self.access_token,
                &kind,
                &context_id,
                &message_id,
            ) {
                Ok(record) => {
                    self.saved_messages.insert(0, record);
                    self.status = "Message saved".to_string();
                }
                Err(error) => self.status = error,
            }
        }
        cx.notify();
    }

    fn jump_to_saved_message(&mut self, entry: SavedMessageSummary, cx: &mut Context<Self>) {
        match entry.kind.as_str() {
            "channel" => {
                let mut target_server_id: Option<String> = None;
                for server in self.servers.clone() {
                    if let Ok(channels) =
                        auth_api::list_channels(&self.server_url, &self.access_token, &server.id)
                    {
                        if channels.iter().any(|c| c.id == entry.context_id) {
                            target_server_id = Some(server.id);
                            break;
                        }
                    }
                }
                let Some(server_id) = target_server_id else {
                    self.status = "Saved channel not found".to_string();
                    cx.notify();
                    return;
                };
                if self.selected_server_id.as_deref() != Some(server_id.as_str()) {
                    self.select_server(server_id, cx);
                } else {
                    self.load_channels();
                }
                self.enter_servers_mode(cx);
                self.select_channel(entry.context_id.clone(), cx);
                if self.selected_server_encrypted() {
                    let ids: Vec<String> = self
                        .encrypted_messages
                        .iter()
                        .map(|m| m.id.clone())
                        .collect();
                    if let Some(ix) = reply_jump_index(&ids, &entry.message_id) {
                        self.encrypted_messages_scroll
                            .scroll_to_item(ix, gpui::ScrollStrategy::Center);
                    }
                } else {
                    let ids: Vec<String> = self.messages.iter().map(|m| m.id.clone()).collect();
                    if let Some(ix) = reply_jump_index(&ids, &entry.message_id) {
                        self.messages_scroll
                            .scroll_to_item(ix, gpui::ScrollStrategy::Center);
                    }
                }
                self.status = "Opened saved message".to_string();
            }
            "direct" => {
                self.enter_direct_mode(cx);
                let Some(item) = self
                    .direct_conversations
                    .iter()
                    .find(|item| item.conversation_id == entry.context_id)
                    .cloned()
                else {
                    self.status = "Saved conversation not found".to_string();
                    cx.notify();
                    return;
                };
                self.select_conversation(item, cx);
                let ids: Vec<String> = self.direct_messages.iter().map(|m| m.id.clone()).collect();
                if let Some(ix) = reply_jump_index(&ids, &entry.message_id) {
                    self.direct_messages_scroll
                        .scroll_to_item(ix, gpui::ScrollStrategy::Center);
                }
                self.status = "Opened saved message".to_string();
            }
            "group" => {
                self.enter_groups_mode(cx);
                let Some(summary) = self
                    .groups
                    .iter()
                    .find(|group| group.id == entry.context_id)
                    .cloned()
                else {
                    self.status = "Saved group not found".to_string();
                    cx.notify();
                    return;
                };
                self.select_group(summary, cx);
                let ids: Vec<String> = self.group_messages.iter().map(|m| m.id.clone()).collect();
                if let Some(ix) = reply_jump_index(&ids, &entry.message_id) {
                    self.group_messages_scroll
                        .scroll_to_item(ix, gpui::ScrollStrategy::Center);
                }
                self.status = "Opened saved message".to_string();
            }
            _ => self.status = "Unknown saved message kind".to_string(),
        }
        cx.notify();
    }

    fn saved_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut panel = div()
            .id("saved-messages-scroll")
            .absolute()
            .top(gpui::px(0.0))
            .right(gpui::px(0.0))
            .w(gpui::px(300.0))
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .bg(rgba(crate::theme::BG_FLOATING))
            .border_l_1()
            .border_color(rgba(crate::theme::BORDER))
            .child(
                div()
                    .text_base()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Saved messages"),
            );
        if self.saved_messages.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .child("Nothing saved yet. Use Save on any message."),
            );
        }
        for entry in &self.saved_messages {
            let jump_entry = entry.clone();
            let remove_kind = entry.kind.clone();
            let remove_context = entry.context_id.clone();
            let remove_message = entry.message_id.clone();
            let short_id: String = entry.message_id.chars().take(8).collect();
            panel = panel.child(
                div()
                    .id(format!(
                        "saved-{}-{}-{}",
                        entry.kind, entry.context_id, entry.message_id
                    ))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_RAISED))
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.jump_to_saved_message(jump_entry.clone(), cx)
                    }))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(format!("{} \u{00b7} {short_id}", entry.kind))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .child(format_time_ms(entry.created_at_ms)),
                            ),
                    )
                    .child(
                        div()
                            .id(format!(
                                "saved-remove-{}-{}-{}",
                                entry.kind, entry.context_id, entry.message_id
                            ))
                            .text_xs()
                            .text_color(rgba(crate::theme::DANGER))
                            .cursor_pointer()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                cx.stop_propagation();
                                screen.toggle_saved_message(
                                    remove_kind.clone(),
                                    remove_context.clone(),
                                    remove_message.clone(),
                                    cx,
                                )
                            }))
                            .child("Remove"),
                    ),
            );
        }
        panel.into_any_element()
    }

    fn load_polls(&mut self) {
        if self.selected_server_encrypted() {
            self.rebuild_encrypted_polls();
            return;
        }
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.polls_by_message.clear();
            return;
        };
        match auth_api::list_polls(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(polls) => {
                self.polls_by_message = polls
                    .into_iter()
                    .map(|poll| (poll.message_id.clone(), poll))
                    .collect();
            }
            Err(error) => self.status = error,
        }
    }

    fn create_poll_action(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let question = self
            .poll_question_input
            .read_with(cx, |input, _| input.content().to_string());
        let mut options: Vec<String> = Vec::new();
        for input in &self.poll_option_inputs {
            let value = input.read_with(cx, |input, _| input.content().to_string());
            let value = value.trim().to_string();
            if !value.is_empty() {
                options.push(value);
            }
        }
        let duration_raw = self
            .poll_duration_input
            .read_with(cx, |input, _| input.content().to_string());
        let duration_seconds: Option<i64> = if duration_raw.trim().is_empty() {
            None
        } else {
            match duration_raw.trim().parse::<i64>() {
                Ok(value) if (1..=604_800).contains(&value) => Some(value),
                _ => {
                    self.status = "poll duration must be 1-604800 seconds (or empty)".to_string();
                    cx.notify();
                    return;
                }
            }
        };
        if self.selected_server_encrypted() {
            let expires_at_ms = duration_seconds.map(|duration| now_ms() + duration * 1000);
            match encrypted_poll_create_payload(&question, &options, expires_at_ms) {
                Some(payload) => {
                    if self.send_encrypted_payload(payload, cx) {
                        self.show_poll_form = false;
                        self.poll_question_input
                            .update(cx, |input, _| input.clear());
                        for input in &self.poll_option_inputs {
                            input.update(cx, |input, _| input.clear());
                        }
                        self.status = "Poll created".to_string();
                        self.rebuild_encrypted_polls();
                    }
                }
                None => {
                    self.status = "check the poll question and options".to_string();
                }
            }
            cx.notify();
            return;
        }
        match auth_api::create_poll(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &question,
            &options,
            duration_seconds,
        ) {
            Ok(_) => {
                self.show_poll_form = false;
                self.poll_question_input
                    .update(cx, |input, _| input.clear());
                for input in &self.poll_option_inputs {
                    input.update(cx, |input, _| input.clear());
                }
                self.status = "Poll created".to_string();
                self.load_polls();
                self.load_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn vote_poll_action(&mut self, poll_id: String, option_id: String, cx: &mut Context<Self>) {
        let ended = self
            .polls_by_message
            .values()
            .find(|poll| poll.id == poll_id)
            .is_some_and(|poll| poll_has_ended(poll.expires_at_ms, now_ms()));
        if ended {
            self.status = "Poll has ended".to_string();
            cx.notify();
            return;
        }
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        if self.selected_server_encrypted() {
            match option_id.parse::<usize>() {
                Ok(option_index) => {
                    if self.send_encrypted_payload(
                        encrypted_poll_vote_payload(&poll_id, option_index),
                        cx,
                    ) {
                        self.status = "Vote recorded".to_string();
                        self.rebuild_encrypted_polls();
                    }
                }
                Err(_) => self.status = "invalid poll option".to_string(),
            }
            cx.notify();
            return;
        }
        match auth_api::vote_poll(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &poll_id,
            &option_id,
        ) {
            Ok(summary) => {
                self.polls_by_message
                    .insert(summary.message_id.clone(), summary);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_poll_action(&mut self, poll_id: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        if self.selected_server_encrypted() {
            self.delete_encrypted_message_action(poll_id, cx);
            return;
        }
        match auth_api::delete_poll(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &poll_id,
        ) {
            Ok(()) => {
                self.status = "Poll deleted".to_string();
                self.load_polls();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn poll_card(&self, poll: &PollSummary, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut card = div()
            .flex()
            .flex_col()
            .gap_1()
            .max_w(gpui::px(432.0))
            .p_2()
            .rounded_md()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_l_2()
            .border_color(rgba(crate::theme::ACCENT))
            .child(
                div()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(poll.question.clone()),
            );
        for option in &poll.options {
            let voted = poll.user_vote_option_id.as_deref() == Some(option.id.as_str());
            let fraction = if poll.total_votes > 0 {
                option.votes as f32 / poll.total_votes as f32
            } else {
                0.0
            };
            let poll_id = poll.id.clone();
            let option_id = option.id.clone();
            card = card.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id(format!("vote-{}-{}", poll.id, option.id))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(if voted {
                                rgba(crate::theme::ACCENT)
                            } else {
                                rgba(crate::theme::BG_PANEL)
                            })
                            .text_sm()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                screen.vote_poll_action(poll_id.clone(), option_id.clone(), cx)
                            }))
                            .child(option.label.clone()),
                    )
                    .child(
                        div()
                            .w(gpui::px(120.0 * fraction))
                            .h(gpui::px(6.0))
                            .rounded_full()
                            .bg(rgba(crate::theme::ACCENT)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .child(format!("{} ({:.0}%)", option.votes, fraction * 100.0)),
                    ),
            );
        }
        let ended = poll_has_ended(poll.expires_at_ms, now_ms());
        card = card.child(
            div()
                .text_xs()
                .text_color(rgba(crate::theme::TEXT_MUTED))
                .child(if ended {
                    "Poll ended".to_string()
                } else {
                    format!("{} votes", poll.total_votes)
                }),
        );
        if poll.created_by == self.current_user_id {
            let delete_poll_id = poll.id.clone();
            card = card.child(
                div()
                    .id(format!("delete-poll-{}", poll.id))
                    .self_start()
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::DANGER))
                    .text_xs()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.delete_poll_action(delete_poll_id.clone(), cx)
                    }))
                    .child("Delete poll"),
            );
        }
        card.into_any_element()
    }

    fn poll_form(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut form = div()
            .w_full()
            .px_4()
            .py_2()
            .flex()
            .flex_col()
            .gap_1()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_t_1()
            .border_color(rgba(0xffffff22))
            .child(labelled_field(
                "Poll question",
                self.poll_question_input.clone(),
            ))
            .child(labelled_field(
                "Duration seconds (optional)",
                self.poll_duration_input.clone(),
            ));
        for input in &self.poll_option_inputs {
            form = form.child(labelled_field("Option", input.clone()));
        }
        form.child(
            div()
                .id("create-poll")
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .bg(rgba(crate::theme::ACCENT))
                .text_sm()
                .on_click(cx.listener(|screen, _, _, cx| screen.create_poll_action(cx)))
                .child("Create poll"),
        )
    }

    fn message_body_element(
        &self,
        text: &str,
        message_id: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut row = div().flex().flex_row().flex_wrap().items_center();
        for (span_index, (kind, span_text)) in parse_inline_markup(text).into_iter().enumerate() {
            let element: gpui::AnyElement = match kind {
                InlineKind::Plain => div().child(span_text).into_any_element(),
                InlineKind::Bold => div()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(span_text)
                    .into_any_element(),
                InlineKind::Italic => div().italic().child(span_text).into_any_element(),
                InlineKind::Underline => div().underline().child(span_text).into_any_element(),
                InlineKind::Mention => div()
                    .text_color(rgba(crate::theme::ACCENT))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(span_text)
                    .into_any_element(),
                InlineKind::Code => div()
                    .bg(rgba(crate::theme::BG_RAISED))
                    .px_1()
                    .rounded_sm()
                    .font_family("monospace")
                    .child(span_text)
                    .into_any_element(),
                InlineKind::Spoiler => {
                    let reveal_key = format!("{message_id}:{span_text}");
                    if self.revealed_spoilers.contains(&reveal_key) {
                        div().child(span_text).into_any_element()
                    } else {
                        div()
                            .id(format!("spoiler-{message_id}-{span_index}"))
                            .bg(rgba(crate::theme::BG_RAISED))
                            .px_1()
                            .rounded_sm()
                            .text_color(rgba(0x00000000))
                            .cursor_pointer()
                            .on_click(cx.listener(move |screen, _, _, cx| {
                                cx.stop_propagation();
                                screen.revealed_spoilers.insert(reveal_key.clone());
                                cx.notify();
                            }))
                            .child(span_text)
                            .into_any_element()
                    }
                }
                InlineKind::Link => {
                    let url = span_text.clone();
                    div()
                        .id(format!("link-{url}"))
                        .text_color(rgba(crate::theme::ACCENT))
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.stop_propagation();
                            cx.open_url(&url)
                        }))
                        .child(span_text)
                        .into_any_element()
                }
            };
            row = row.child(element);
        }
        row
    }

    fn copy_message_text(&mut self, body: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(body));
        self.status = "Copied to clipboard".to_string();
        cx.notify();
    }

    fn jump_to_quick_target(&mut self, target: QuickTarget, cx: &mut Context<Self>) {
        self.show_quick_switch = false;
        match target.kind {
            QuickTargetKind::Channel => {
                self.enter_servers_mode(cx);
                if self.selected_server_id.as_deref() != target.server_id.as_deref() {
                    if let Some(server_id) = target.server_id.clone() {
                        self.select_server(server_id, cx);
                    }
                }
                self.select_channel(target.id.clone(), cx);
            }
            QuickTargetKind::Direct => {
                self.enter_direct_mode(cx);
                if let Some(item) = self
                    .direct_conversations
                    .iter()
                    .find(|item| item.conversation_id == target.id)
                    .cloned()
                {
                    self.select_conversation(item, cx);
                }
            }
            QuickTargetKind::Server => {
                self.enter_servers_mode(cx);
                self.select_server(target.id.clone(), cx);
            }
            QuickTargetKind::Group => {
                self.enter_groups_mode(cx);
                if let Some(group) = self
                    .groups
                    .iter()
                    .find(|group| group.id == target.id)
                    .cloned()
                {
                    self.select_group(group, cx);
                }
            }
        }
        cx.notify();
    }

    fn quick_switch_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.show_quick_switch {
            return div().into_any_element();
        }
        let query = self
            .quick_query_input
            .read_with(cx, |input, _| input.content().to_string());
        let targets = quick_targets(
            &query,
            &self.channels,
            &self.direct_conversations,
            &self.groups,
            &self.servers,
            self.selected_server_id.as_deref().unwrap_or_default(),
        );
        let mut panel = div()
            .w_96()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_lg()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_1()
            .border_color(rgba(0xffffff22))
            .child(self.quick_query_input.clone());
        if targets.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .child("No matches"),
            );
        }
        for (index, target) in targets.into_iter().enumerate() {
            let target_label = target.label.clone();
            panel = panel.child(
                div()
                    .id(format!("quick-target-{}", target.id))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if index == self.quick_selected {
                        rgba(crate::theme::ACCENT)
                    } else {
                        rgba(crate::theme::BG_PANEL)
                    })
                    .text_sm()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.jump_to_quick_target(target.clone(), cx)
                    }))
                    .child(target_label),
            );
        }
        panel.into_any_element()
    }

    fn shortcuts_panel(&self) -> gpui::AnyElement {
        if !self.show_shortcuts {
            return div().into_any_element();
        }
        let mut panel = div()
            .w_112()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_lg()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .px_2()
                    .child("Keyboard shortcuts"),
            );
        for (keys, label) in [
            ("Ctrl+K / Cmd+K", "Quick switcher (channels, DMs, groups)"),
            ("Up / Down + Enter", "Navigate and open"),
            ("Esc", "Close the quick switcher or this panel"),
            ("Double-click", "Edit your own message"),
            ("?", "Toggle this help"),
        ] {
            panel = panel.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .w(gpui::px(130.0))
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(keys),
                    )
                    .child(div().text_sm().child(label)),
            );
        }
        panel.into_any_element()
    }

    fn load_blocked(&mut self) {
        if let Ok(users) = auth_api::list_blocked_users(&self.server_url, &self.access_token) {
            self.blocked_users = users.into_iter().map(|user| user.id).collect();
        }
    }

    fn toggle_block_user(&mut self, user_id: String, cx: &mut Context<Self>) {
        let result = if self.blocked_users.contains(&user_id) {
            auth_api::unblock_user(&self.server_url, &self.access_token, &user_id)
        } else {
            auth_api::block_user(&self.server_url, &self.access_token, &user_id).map(|_| ())
        };
        match result {
            Ok(()) => {
                self.load_blocked();
                self.status = "Block list updated".to_string();
                match self.mode {
                    HomeMode::Servers => self.load_messages(),
                    HomeMode::Direct => self.load_direct_messages(),
                    HomeMode::Groups => self.load_group_messages(),
                }
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_reactions_for(&mut self, context_kind: &str, context_id: &str) {
        self.reactions_by_message.clear();
        if let Ok(reactions) = auth_api::list_reactions(
            &self.server_url,
            &self.access_token,
            context_kind,
            context_id,
        ) {
            for reaction in reactions {
                self.reactions_by_message
                    .entry(reaction.message_id.clone())
                    .or_default()
                    .push(reaction);
            }
        }
    }

    fn toggle_reaction(
        &mut self,
        context_kind: String,
        context_id: String,
        message_id: String,
        emoji: String,
        cx: &mut Context<Self>,
    ) {
        let mine = self
            .reactions_by_message
            .get(&message_id)
            .map(|list| {
                list.iter()
                    .any(|r| r.emoji == emoji && r.user_id == self.current_user_id)
            })
            .unwrap_or(false);
        let result = if mine {
            auth_api::remove_reaction(
                &self.server_url,
                &self.access_token,
                &context_kind,
                &context_id,
                &message_id,
                &emoji,
            )
        } else {
            auth_api::add_reaction(
                &self.server_url,
                &self.access_token,
                &context_kind,
                &context_id,
                &message_id,
                &emoji,
            )
            .map(|_| ())
        };
        if let Err(error) = result {
            self.status = error;
        } else {
            self.load_reactions_for(&context_kind, &context_id);
        }
        cx.notify();
    }

    fn reaction_row(
        &self,
        context_kind: &str,
        context_id: &str,
        message_id: &str,
        preview: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut row = div().flex().flex_row().gap_1();
        if let Some(list) = self.reactions_by_message.get(message_id) {
            for (emoji, count, _mine) in group_reactions(list, &self.current_user_id) {
                let kind = context_kind.to_string();
                let context = context_id.to_string();
                let message = message_id.to_string();
                let chosen = emoji.clone();
                row = row.child(
                    div()
                        .id(format!("react-{message_id}-{emoji}"))
                        .px_2()
                        .py_0p5()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.toggle_reaction(
                                kind.clone(),
                                context.clone(),
                                message.clone(),
                                chosen.clone(),
                                cx,
                            )
                        }))
                        .child(format!("{emoji} {count}")),
                );
            }
        }
        let kind = context_kind.to_string();
        let context = context_id.to_string();
        let message = message_id.to_string();
        if self.is_hovered(message_id) {
            row = row.child(
                div()
                    .id(format!("react-add-{message_id}"))
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_0p5()
                    .text_color(rgba(0xa6adc8ff))
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.toggle_reaction(
                            kind.clone(),
                            context.clone(),
                            message.clone(),
                            "👍".to_string(),
                            cx,
                        )
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_0p5()
                            .child(app_icon("smile", 14.0))
                            .child(div().text_xs().child("+")),
                    ),
            );
        }
        row
    }

    /// Downloads one attachment (decrypting it with the MLS group when a
    /// group id is supplied) and caches the decoded image.
    fn fetch_attachment_image(
        &mut self,
        provider: Option<&crate::mls_keys::MlsProvider>,
        group_id: Option<&str>,
        file_id: &str,
    ) {
        if self.attachment_images.contains_key(file_id) {
            return;
        }
        let Ok(response) = auth_api::download_url(&self.server_url, &self.access_token, file_id)
        else {
            return;
        };
        let Ok(bytes) = auth_api::download_bytes(&response.download_url) else {
            return;
        };
        let plain = match (provider, group_id) {
            (Some(provider), Some(group_id)) => {
                match crate::mls_session::decrypt_file(provider, group_id, &bytes) {
                    Ok(decrypted) => decrypted,
                    Err(_) => return,
                }
            }
            _ => bytes,
        };
        if let Ok(image) = decode_image(&plain) {
            self.attachment_images.insert(file_id.to_string(), image);
        }
        if let Ok(thumbnail) = make_thumbnail(&plain, 320) {
            self.attachment_thumbnails
                .insert(file_id.to_string(), thumbnail);
        }
    }

    /// Downloads the attachment (decrypting it inside MLS contexts) into
    /// the user's Downloads folder under its original name.
    fn download_attachment(
        &mut self,
        file_id: String,
        group_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let outcome = (|| -> Result<std::path::PathBuf, String> {
            let response = auth_api::download_url(&self.server_url, &self.access_token, &file_id)?;
            let name = attachment_download_name(&response.download_url, &file_id);
            let bytes = auth_api::download_bytes(&response.download_url)?;
            let plain = match &group_id {
                Some(group_id) => {
                    let provider = crate::mls_keys::MlsProvider::open(
                        &crate::mls_keys::default_provider_path(),
                    )
                    .map_err(|error| format!("MLS storage unavailable: {error}"))?;
                    crate::mls_session::decrypt_file(&provider, group_id, &bytes)?
                }
                None => bytes,
            };
            let dir = downloads_dir();
            std::fs::create_dir_all(&dir)
                .map_err(|error| format!("create downloads folder: {error}"))?;
            let path = unique_download_path(&dir, &name);
            std::fs::write(&path, &plain).map_err(|error| format!("save {name}: {error}"))?;
            Ok(path)
        })();
        match outcome {
            Ok(path) => self.status = format!("Saved attachment to {}", path.display()),
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn attachment_element(
        &self,
        file_id: &str,
        group_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let inner = match self
            .attachment_thumbnails
            .get(file_id)
            .or_else(|| self.attachment_images.get(file_id))
        {
            Some(image) => gpui::img(gpui::ImageSource::Render(image.clone()))
                .max_h(gpui::px(240.0))
                .into_any_element(),
            None => div()
                .text_sm()
                .text_color(rgba(crate::theme::TEXT_MUTED))
                .child("[attachment \u{2014} click to download]")
                .into_any_element(),
        };
        let click_file_id = file_id.to_string();
        div()
            .id(format!("attachment-{file_id}"))
            .cursor_pointer()
            .on_click(cx.listener(move |screen, _, _, cx| {
                screen.download_attachment(click_file_id.clone(), group_id.clone(), cx)
            }))
            .child(inner)
            .into_any_element()
    }

    fn fetch_avatar_image(&mut self, file_id: &str) {
        if self.avatar_images.contains_key(file_id) {
            return;
        }
        let downloaded = auth_api::download_url(&self.server_url, &self.access_token, file_id)
            .and_then(|response| auth_api::download_bytes(&response.download_url));
        if let Ok(bytes) = downloaded {
            if let Ok(image) = decode_image(&bytes) {
                self.avatar_images.insert(file_id.to_string(), image);
            }
        }
    }

    fn load_avatar_images(&mut self) {
        let mut file_ids: Vec<String> = self.avatar_files.values().cloned().collect();
        for server in &self.servers {
            if let Some(file_id) = &server.icon_file_id {
                file_ids.push(file_id.clone());
            }
        }
        for file_id in file_ids {
            self.fetch_avatar_image(&file_id);
        }
    }

    pub(crate) fn set_avatar_file(&mut self, user_id: String, file_id: String) {
        self.avatar_files.insert(user_id, file_id.clone());
        self.fetch_avatar_image(&file_id);
    }

    /// Avatar image when cached for this user, otherwise the initials
    /// circle used everywhere else.
    fn avatar_element(&self, author_id: &str, label: &str) -> gpui::AnyElement {
        if let Some(file_id) = self.avatar_files.get(author_id) {
            if let Some(image) = self.avatar_images.get(file_id) {
                return div()
                    .w(gpui::px(40.0))
                    .h(gpui::px(40.0))
                    .rounded_full()
                    .overflow_hidden()
                    .child(
                        gpui::img(gpui::ImageSource::Render(image.clone()))
                            .w(gpui::px(40.0))
                            .h(gpui::px(40.0)),
                    )
                    .into_any_element();
            }
        }
        avatar_circle(author_id, label).into_any_element()
    }

    fn load_attachment_images(&mut self) {
        let mut missing: Vec<String> = Vec::new();
        for message in &self.messages {
            for file_id in &message.attachment_ids {
                if !self.attachment_images.contains_key(file_id) && !missing.contains(file_id) {
                    missing.push(file_id.clone());
                }
            }
        }
        for file_id in missing {
            let bytes = auth_api::download_url(&self.server_url, &self.access_token, &file_id)
                .and_then(|response| auth_api::download_bytes(&response.download_url));
            if let Ok(bytes) = bytes {
                if let Ok(image) = decode_image(&bytes) {
                    self.attachment_images.insert(file_id.clone(), image);
                }
                if let Ok(thumbnail) = make_thumbnail(&bytes, 320) {
                    self.attachment_thumbnails.insert(file_id, thumbnail);
                }
            }
        }
    }

    fn create_thread_from_message(
        &mut self,
        message_id: String,
        body: String,
        cx: &mut Context<Self>,
    ) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        // On encrypted servers the title becomes visible server-side metadata,
        // so never derive it from the decrypted body.
        let title = if self.selected_server_encrypted() {
            "Thread".to_string()
        } else {
            thread_title_from_body(&body)
        };
        match auth_api::create_thread(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &title,
            Some(&message_id),
        ) {
            Ok(thread) => {
                if self.selected_server_encrypted()
                    && !self.establish_encrypted_channel(&server_id, &thread.id)
                {
                    cx.notify();
                    return;
                }
                self.status = format!("Thread created: {}", thread.name);
                self.load_threads();
                self.select_channel(thread.id.clone(), cx);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_threads(&mut self) {
        self.threads.clear();
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        if let Ok(threads) = auth_api::list_threads(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            self.threads = threads;
        }
        self.forum_topics.clear();
        let selected_is_forum = self
            .channels
            .iter()
            .any(|channel| channel.id == channel_id && channel.kind == "forum");
        if selected_is_forum {
            if let Ok(topics) = auth_api::list_forum_topics(
                &self.server_url,
                &self.access_token,
                &server_id,
                &channel_id,
            ) {
                self.forum_topics = topics;
            }
        }
    }

    fn selected_channel_is_voice(&self) -> bool {
        self.selected_channel_id.as_ref().is_some_and(|channel_id| {
            self.channels
                .iter()
                .any(|channel| &channel.id == channel_id && channel.kind == "voice")
        })
    }

    fn refresh_voice_count(&mut self, channel_id: &str) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        if let Ok(participants) = auth_api::list_voice_participants(
            &self.server_url,
            &self.access_token,
            &server_id,
            channel_id,
        ) {
            self.voice_counts
                .insert(channel_id.to_string(), participants.len() as i64);
        }
    }

    fn refresh_voice_participants(&mut self) {
        self.voice_participants.clear();
        if !self.selected_channel_is_voice() {
            return;
        }
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        if let Ok(participants) = auth_api::list_voice_participants(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            self.voice_participants = participants;
            self.voice_counts
                .insert(channel_id.clone(), self.voice_participants.len() as i64);
            self.voice_participants_by_channel
                .insert(channel_id.clone(), self.voice_participants.clone());
        }
    }

    fn derive_voice_e2ee_key(&self) -> Result<Vec<u8>, String> {
        let group_id = self
            .channel_mls_id
            .clone()
            .ok_or_else(|| "open the encrypted channel once to enable E2EE voice".to_string())?;
        self.derive_e2ee_key_for_group(&group_id)
    }

    fn derive_e2ee_key_for_group(&self, group_id: &str) -> Result<Vec<u8>, String> {
        let provider =
            crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())?;
        crate::mls_session::export_group_secret(&provider, group_id)
    }

    fn start_context_call(&mut self, kind: &str, cx: &mut Context<Self>) {
        let (joined, mls_id) = match kind {
            "direct" => {
                let Some(conversation_id) = self.selected_conversation_id.clone() else {
                    self.status = "select a conversation first".to_string();
                    cx.notify();
                    return;
                };
                (
                    auth_api::join_dm_call(&self.server_url, &self.access_token, &conversation_id),
                    self.direct_group_id.clone(),
                )
            }
            _ => {
                let Some(group_id) = self.selected_group_id.clone() else {
                    self.status = "select a group first".to_string();
                    cx.notify();
                    return;
                };
                (
                    auth_api::join_group_call(&self.server_url, &self.access_token, &group_id),
                    self.group_mls_id.clone(),
                )
            }
        };
        let joined = match joined {
            Ok(joined) => joined,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let Some(mls_id) = mls_id else {
            self.status = "encrypted group is not available yet".to_string();
            cx.notify();
            return;
        };
        let e2ee_key = match self.derive_e2ee_key_for_group(&mls_id) {
            Ok(key) => Some(key),
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match crate::voice_client::VoiceClient::join(
            &joined.livekit_url,
            &joined.token,
            true,
            self.voice_camera_on,
            self.voice_screen_on,
            e2ee_key,
        ) {
            Ok(client) => {
                client.set_mic_muted(!self.voice_mic_on);
                client.set_camera_muted(!self.voice_camera_on);
                client.set_screen_muted(!self.voice_screen_on);
                self.voice_camera_published = self.voice_camera_on;
                self.voice_screen_published = self.voice_screen_on;
                self.voice_camera_capture_stopped = false;
                self.voice_screen_capture_stopped = false;
                self.voice_client = Some(client);
                self.active_call_kind = Some(kind.to_string());
                self.status = format!("In call in {}", joined.room_name);
            }
            Err(error) => self.status = format!("Voice media failed: {error}"),
        }
        cx.notify();
    }

    fn hangup_call(&mut self, cx: &mut Context<Self>) {
        if let Some(client) = self.voice_client.take() {
            client.stop();
        }
        self.active_call_kind = None;
        self.voice_camera_published = false;
        self.voice_screen_published = false;
        self.voice_camera_capture_stopped = false;
        self.voice_screen_capture_stopped = false;
        self.status = "Call ended".to_string();
        cx.notify();
    }

    fn call_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut bar = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_2()
            .bg(rgba(crate::theme::BG_RAISED))
            .border_b_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().text_sm().child("Call in progress"))
                    .child(
                        div()
                            .id("end-call")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(crate::theme::DANGER))
                            .text_sm()
                            .on_click(cx.listener(|screen, _, _, cx| screen.hangup_call(cx)))
                            .child("End call"),
                    ),
            );
        if let Some(client) = &self.voice_client {
            let frames = client.video_frames();
            if !frames.is_empty() {
                let mut row = div().flex().flex_row().flex_wrap().gap_2();
                for (_identity, image) in &frames {
                    row = row.child(
                        div()
                            .w(gpui::px(160.0))
                            .h(gpui::px(90.0))
                            .rounded_md()
                            .overflow_hidden()
                            .child(
                                gpui::img(gpui::ImageSource::Render(image.clone()))
                                    .w(gpui::px(160.0))
                                    .h(gpui::px(90.0)),
                            ),
                    );
                }
                bar = bar.child(row);
            }
        }
        bar
    }

    fn join_voice(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a voice channel first".to_string();
            cx.notify();
            return;
        };
        self.join_voice_channel(&server_id, &channel_id, cx);
    }

    fn join_voice_channel(&mut self, server_id: &str, channel_id: &str, cx: &mut Context<Self>) {
        let server_id = server_id.to_string();
        let channel_id = channel_id.to_string();
        match auth_api::join_voice_channel(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(joined) => {
                let e2ee_key = if self.selected_server_encrypted() {
                    match self.derive_voice_e2ee_key() {
                        Ok(key) => Some(key),
                        Err(error) => {
                            self.status = error;
                            cx.notify();
                            return;
                        }
                    }
                } else {
                    None
                };
                match crate::voice_client::VoiceClient::join(
                    &joined.livekit_url,
                    &joined.token,
                    true,
                    self.voice_camera_on,
                    self.voice_screen_on,
                    e2ee_key,
                ) {
                    Ok(client) => {
                        client.set_mic_muted(!self.voice_mic_on);
                        client.set_camera_muted(!self.voice_camera_on);
                        self.voice_camera_published = self.voice_camera_on;
                        self.voice_camera_capture_stopped = false;
                        client.set_screen_muted(!self.voice_screen_on);
                        self.voice_screen_published = self.voice_screen_on;
                        self.voice_screen_capture_stopped = false;
                        self.voice_client = Some(client);
                        self.active_call_kind = Some("server".to_string());
                        self.joined_voice_channel_id = Some(channel_id.clone());
                        self.refresh_voice_participants();
                        self.status = format!(
                            "Joined voice room {} at {}",
                            joined.room_name, joined.livekit_url
                        );
                    }
                    Err(error) => {
                        self.status = format!("Voice media failed: {error}");
                        let _ = auth_api::leave_voice_channel(
                            &self.server_url,
                            &self.access_token,
                            &server_id,
                            &channel_id,
                        );
                    }
                }
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn leave_voice(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            cx.notify();
            return;
        };
        match auth_api::leave_voice_channel(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(()) => {
                if let Some(client) = self.voice_client.take() {
                    client.stop();
                }
                self.joined_voice_channel_id = None;
                self.voice_camera_published = false;
                self.voice_camera_capture_stopped = false;
                self.voice_screen_published = false;
                self.voice_screen_capture_stopped = false;
                self.refresh_voice_participants();
                self.status = "Left voice channel".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    /// Uploads the file named in the attach-path field (when set) directly
    /// to Garage — encrypting it with the MLS group first in encrypted
    /// contexts — and returns its file id for the outgoing message.
    fn prepare_attachment_upload(
        &mut self,
        cx: &mut Context<Self>,
        group_id: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let path = self
            .attach_path_input
            .read_with(cx, |input, _| input.content().to_string());
        let path = path.trim().to_string();
        if path.is_empty() {
            return Ok(Vec::new());
        }
        let bytes = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
        if attachment_too_large(bytes.len()) {
            return Err("attachment is larger than 100 MB".to_string());
        }
        let filename = std::path::Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string());

        let (upload_bytes, content_type) = if let Some(group_id) = group_id {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())?;
            let signer = self
                .current_signer(&provider)
                .ok_or_else(|| self.status.clone())?;
            let encrypted = crate::mls_session::encrypt_file(&provider, group_id, &signer, &bytes)?;
            (encrypted, "application/octet-stream".to_string())
        } else {
            (bytes, guess_content_type(&path).to_string())
        };

        let presigned = match self.mode {
            HomeMode::Servers => {
                let (Some(server_id), Some(channel_id)) = (
                    self.selected_server_id.clone(),
                    self.selected_channel_id.clone(),
                ) else {
                    return Err("select a channel first".to_string());
                };
                auth_api::presign_attachment(
                    &self.server_url,
                    &self.access_token,
                    &server_id,
                    &channel_id,
                    &filename,
                    &content_type,
                    upload_bytes.len() as i64,
                )
            }
            HomeMode::Direct => {
                let Some(conversation_id) = self.selected_conversation_id.clone() else {
                    return Err("select a conversation first".to_string());
                };
                auth_api::presign_direct_attachment(
                    &self.server_url,
                    &self.access_token,
                    &conversation_id,
                    &filename,
                    &content_type,
                    upload_bytes.len() as i64,
                )
            }
            HomeMode::Groups => {
                let Some(group_id) = self.selected_group_id.clone() else {
                    return Err("select a group first".to_string());
                };
                auth_api::presign_group_attachment(
                    &self.server_url,
                    &self.access_token,
                    &group_id,
                    &filename,
                    &content_type,
                    upload_bytes.len() as i64,
                )
            }
        }?;

        auth_api::upload_presigned(&presigned.upload_url, &content_type, &upload_bytes)?;

        let completed = match self.mode {
            HomeMode::Servers => {
                let (Some(server_id), Some(channel_id)) = (
                    self.selected_server_id.clone(),
                    self.selected_channel_id.clone(),
                ) else {
                    return Err("select a channel first".to_string());
                };
                auth_api::complete_attachment(
                    &self.server_url,
                    &self.access_token,
                    &server_id,
                    &channel_id,
                    &presigned.file_id,
                    None,
                )
            }
            HomeMode::Direct => {
                let Some(conversation_id) = self.selected_conversation_id.clone() else {
                    return Err("select a conversation first".to_string());
                };
                auth_api::complete_direct_attachment(
                    &self.server_url,
                    &self.access_token,
                    &conversation_id,
                    &presigned.file_id,
                    None,
                )
            }
            HomeMode::Groups => {
                let Some(group_id) = self.selected_group_id.clone() else {
                    return Err("select a group first".to_string());
                };
                auth_api::complete_group_attachment(
                    &self.server_url,
                    &self.access_token,
                    &group_id,
                    &presigned.file_id,
                    None,
                )
            }
        }?;

        self.attach_path_input.update(cx, |input, _| input.clear());
        Ok(vec![completed.id])
    }

    fn run_search(&mut self, cx: &mut Context<Self>) {
        let query = self
            .server_search_input
            .read_with(cx, |input, _| input.content().to_string());
        if query.trim().is_empty() {
            self.message_search_results.clear();
            cx.notify();
            return;
        }
        let local_hits = |entries: &std::collections::HashMap<String, String>,
                          channel_id: &str,
                          author: &str| {
            crate::local_search::search_texts(
                &entries
                    .iter()
                    .map(|(id, text)| (id.clone(), text.clone()))
                    .collect::<Vec<_>>(),
                &query,
            )
            .into_iter()
            .map(|message_id| discord_core::search::SearchHitSummary {
                body: entries.get(&message_id).cloned().unwrap_or_default(),
                message_id,
                channel_id: channel_id.to_string(),
                channel_name: self
                    .channels
                    .iter()
                    .find(|channel| channel.id == channel_id)
                    .map(|channel| channel.name.clone())
                    .unwrap_or_default(),
                author_id: author.to_string(),
                author_display_name: if author.is_empty() {
                    self.selected_peer
                        .as_ref()
                        .map(|peer| peer.display_name.clone())
                        .unwrap_or_default()
                } else {
                    author.to_string()
                },
                created_at_ms: 0,
            })
            .collect::<Vec<_>>()
        };
        self.message_search_results = match self.mode {
            HomeMode::Direct => local_hits(
                &self.direct_plaintext,
                self.selected_conversation_id.as_deref().unwrap_or_default(),
                "",
            ),
            HomeMode::Groups => local_hits(
                &self.group_plaintext,
                self.selected_group_id.as_deref().unwrap_or_default(),
                "",
            ),
            HomeMode::Servers => {
                if self.selected_server_encrypted() {
                    local_hits(
                        &self.encrypted_plaintext,
                        self.selected_channel_id.as_deref().unwrap_or_default(),
                        "",
                    )
                } else if let Some(server_id) = self.selected_server_id.clone() {
                    match auth_api::search_server(
                        &self.server_url,
                        &self.access_token,
                        &server_id,
                        query.trim(),
                        50,
                    ) {
                        Ok(hits) => hits,
                        Err(error) => {
                            self.status = error;
                            Vec::new()
                        }
                    }
                } else {
                    Vec::new()
                }
            }
        };
        self.status = format!("{} search result(s)", self.message_search_results.len());
        cx.notify();
    }

    fn search_row(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .px_4()
            .py_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(self.server_search_input.clone()))
            .child(
                div()
                    .id("run-search")
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .on_click(cx.listener(|screen, _, _, cx| screen.run_search(cx)))
                    .child("Search"),
            )
    }

    /// Scrolls the current list to a message, loading older pages
    /// (bounded) until it appears.
    fn jump_to_message(&mut self, message_id: &str) {
        for _ in 0..20 {
            let ids: Vec<String> = match self.mode {
                HomeMode::Servers => {
                    if self.selected_server_encrypted() {
                        self.encrypted_messages
                            .iter()
                            .map(|message| message.id.clone())
                            .collect()
                    } else {
                        self.messages
                            .iter()
                            .map(|message| message.id.clone())
                            .collect()
                    }
                }
                HomeMode::Direct => self
                    .direct_messages
                    .iter()
                    .map(|message| message.id.clone())
                    .collect(),
                HomeMode::Groups => self
                    .group_messages
                    .iter()
                    .map(|message| message.id.clone())
                    .collect(),
            };
            if let Some(ix) = reply_jump_index(&ids, message_id) {
                self.active_scroll_handle()
                    .scroll_to_item(ix, gpui::ScrollStrategy::Center);
                return;
            }
            if self.history_exhausted {
                break;
            }
            self.load_older_messages();
        }
        self.status = "Message not in loaded history".to_string();
    }

    fn search_results_list(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut list = div().flex().flex_col().gap_1().px_4();
        for hit in &self.message_search_results {
            let channel_id = hit.channel_id.clone();
            let hit_message_id = hit.message_id.clone();
            let body = hit.body.clone();
            list = list.child(
                div()
                    .id(format!("search-hit-{}", hit.message_id))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff11))
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        if screen.mode == HomeMode::Servers
                            && screen.selected_channel_id.as_deref() != Some(channel_id.as_str())
                        {
                            screen.select_channel(channel_id.clone(), cx);
                        }
                        screen.jump_to_message(&hit_message_id);
                        screen.status = body.clone();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(hit.body.clone())
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .child(format!(
                                        "#{} \u{00b7} {} \u{00b7} {}",
                                        hit.channel_name,
                                        hit.author_display_name,
                                        format_time_ms(hit.created_at_ms)
                                    )),
                            ),
                    ),
            );
        }
        list
    }

    fn create_forum_tag(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(forum_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a forum first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .forum_tag_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::create_forum_tag(
            &self.server_url,
            &self.access_token,
            &server_id,
            &forum_id,
            name.trim(),
        ) {
            Ok(created) => {
                self.forum_tag_input.update(cx, |input, _| input.clear());
                self.status = format!("Created tag {}", created.name);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn create_thread(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let title = self
            .thread_title_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::create_thread(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            title.trim(),
            None,
        ) {
            Ok(created) => {
                if self.selected_server_encrypted()
                    && !self.establish_encrypted_channel(&server_id, &created.id)
                {
                    cx.notify();
                    return;
                }
                self.thread_title_input.update(cx, |input, _| input.clear());
                self.show_new_thread = false;
                self.load_threads();
                self.status = format!("Created thread {}", created.name);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_messages(&mut self) {
        self.load_threads();
        if self.selected_server_encrypted() {
            self.load_encrypted_channel_messages();
            return;
        }
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.messages.clear();
            return;
        };
        self.unread_boundary_ms = self
            .read_positions
            .get(&Self::unread_key("channel", &channel_id))
            .copied();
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
                self.messages
                    .retain(|message| !self.blocked_users.contains(&message.author_id));
                self.history_exhausted = false;
                self.load_polls();
                self.scroll_to_newest(&self.messages_scroll, self.messages.len());
                self.load_attachment_images();
                let latest = self
                    .messages
                    .iter()
                    .map(|message| message.created_at_ms)
                    .max()
                    .unwrap_or(0);
                let channel_id = channel_id.clone();
                self.load_reactions_for("channel", &channel_id);
                self.mark_context_read("channel", &channel_id, latest);
            }
            Err(error) => {
                self.messages.clear();
                self.status = error;
            }
        }
    }

    fn load_encrypted_channel_messages(&mut self) {
        self.polls_by_message.clear();
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.encrypted_messages.clear();
            self.encrypted_plaintext.clear();
            return;
        };
        self.unread_boundary_ms = self
            .read_positions
            .get(&Self::unread_key("channel", &channel_id))
            .copied();
        let summaries = match auth_api::list_encrypted_channel_messages(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            50,
            None,
        ) {
            Ok(summaries) => summaries,
            Err(error) => {
                self.encrypted_messages.clear();
                self.encrypted_plaintext.clear();
                self.status = error;
                return;
            }
        };

        let mut plaintext = std::collections::HashMap::new();
        if let Some(group_mls_id) = self.channel_mls_id.clone() {
            if let Ok(provider) =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
            {
                if let Ok(commits) = auth_api::list_channel_commits(
                    &self.server_url,
                    &self.access_token,
                    &server_id,
                    &channel_id,
                ) {
                    for commit in &commits {
                        if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                            let _ = crate::mls_session::apply_commit(
                                &provider,
                                &group_mls_id,
                                &commit_bytes,
                            );
                        }
                    }
                }
                for summary in &summaries {
                    let text = STANDARD
                        .decode(&summary.ciphertext_b64)
                        .ok()
                        .and_then(|bytes| {
                            crate::mls_session::decrypt_direct(&provider, &group_mls_id, &bytes)
                                .ok()
                        })
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                        .unwrap_or_else(|| "[undecryptable message]".to_string());
                    plaintext.insert(summary.id.clone(), text);
                }
            }
        }
        self.status = format!("{} encrypted message(s)", summaries.len());
        let latest_encrypted = summaries
            .iter()
            .map(|message| message.created_at_ms)
            .max()
            .unwrap_or(0);
        self.encrypted_messages = summaries;
        self.encrypted_messages
            .retain(|message| !self.blocked_users.contains(&message.sender_user_id));
        self.history_exhausted = false;
        self.scroll_to_newest(
            &self.encrypted_messages_scroll,
            self.encrypted_messages.len(),
        );
        {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()).ok();
            let ids: Vec<String> = self
                .encrypted_messages
                .iter()
                .flat_map(|m| m.attachment_ids.iter().cloned())
                .collect();
            let group_id = self.channel_mls_id.clone();
            for file_id in ids {
                self.fetch_attachment_image(provider.as_ref(), group_id.as_deref(), &file_id);
            }
        }
        self.load_reactions_for("channel", &channel_id);
        self.mark_context_read("channel", &channel_id, latest_encrypted);
        self.encrypted_plaintext = plaintext;
        self.rebuild_encrypted_polls();
    }

    fn save_encrypted_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id), Some(group_mls_id), Some(message_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
            self.channel_mls_id.clone(),
            self.editing_message_id.clone(),
        ) else {
            return;
        };
        let body = self
            .edit_input
            .read_with(cx, |input, _| input.content().to_string());
        if body.trim().is_empty() {
            self.status = "message cannot be empty".to_string();
            cx.notify();
            return;
        }
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let Some(signer) = self.current_signer(&provider) else {
            cx.notify();
            return;
        };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &group_mls_id,
            &signer,
            body.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::edit_encrypted_channel_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &message_id,
            &ciphertext,
        ) {
            Ok(_) => {
                self.editing_message_id = None;
                self.encrypted_plaintext.insert(message_id, body);
                self.status = "Message edited".to_string();
                self.load_encrypted_channel_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_encrypted_message_action(&mut self, message_id: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        match auth_api::delete_encrypted_channel_message(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &message_id,
        ) {
            Ok(()) => {
                self.status = "Message deleted".to_string();
                self.load_encrypted_channel_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn send_encrypted_payload(&mut self, text: String, cx: &mut Context<Self>) -> bool {
        let (Some(server_id), Some(channel_id), Some(group_mls_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
            self.channel_mls_id.clone(),
        ) else {
            self.status = "encrypted channel group is not available yet".to_string();
            cx.notify();
            return false;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return false;
                }
            };
        let Some(signer) = self.current_signer(&provider) else {
            cx.notify();
            return false;
        };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &group_mls_id,
            &signer,
            text.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return false;
            }
        };
        match auth_api::send_encrypted_channel_message_with_attachments(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &ciphertext,
            &[],
            None,
        ) {
            Ok(sent) => {
                self.encrypted_plaintext.insert(sent.id.clone(), text);
                self.encrypted_messages.insert(0, sent);
                self.scroll_to_newest(
                    &self.encrypted_messages_scroll,
                    self.encrypted_messages.len(),
                );
                true
            }
            Err(error) => {
                self.status = error;
                cx.notify();
                false
            }
        }
    }

    fn send_encrypted_current_message(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id), Some(group_mls_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
            self.channel_mls_id.clone(),
        ) else {
            self.status = "encrypted channel group is not available yet".to_string();
            cx.notify();
            return;
        };
        let body = self
            .composer_input
            .read_with(cx, |input, _| input.content().to_string());
        if body.trim().is_empty() {
            return;
        }
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let Some(signer) = self.current_signer(&provider) else {
            cx.notify();
            return;
        };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &group_mls_id,
            &signer,
            body.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let mls_group = self.channel_mls_id.clone();
        let attachment_ids = match self.prepare_attachment_upload(cx, mls_group.as_deref()) {
            Ok(ids) => ids,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::send_encrypted_channel_message_with_attachments(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &ciphertext,
            &attachment_ids,
            self.replying_to_id.as_deref(),
        ) {
            Ok(sent) => {
                self.replying_to_id = None;
                self.replying_to_preview.clear();
                self.encrypted_plaintext.insert(sent.id.clone(), body);
                self.encrypted_messages.insert(0, sent);
                self.scroll_to_newest(
                    &self.encrypted_messages_scroll,
                    self.encrypted_messages.len(),
                );
                self.composer_input.update(cx, |input, _| input.clear());
                self.clear_current_draft();
                self.status = "Message sent".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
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
        if self.selected_server_encrypted() {
            self.send_encrypted_current_message(cx);
            return;
        }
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
        let attachment_ids = match self.prepare_attachment_upload(cx, None) {
            Ok(ids) => ids,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::send_message_with_attachments(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &body,
            &attachment_ids,
            self.replying_to_id.as_deref(),
        ) {
            Ok(sent) => {
                self.replying_to_id = None;
                self.replying_to_preview.clear();
                self.messages.insert(0, sent);
                self.scroll_to_newest(&self.messages_scroll, self.messages.len());
                self.composer_input.update(cx, |input, _| input.clear());
                self.clear_current_draft();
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

    fn add_friend_search(&mut self, cx: &mut Context<Self>) {
        let query = self
            .friends_search_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::search_users(&self.server_url, &self.access_token, &query) {
            Ok(results) => {
                self.status = format!("{} user(s) found", results.len());
                self.search_results = results;
                self.selected_peer = None;
                self.peer_devices.clear();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn dm_placeholder_page(
        &self,
        title: &'static str,
        icon: &'static str,
        body: &'static str,
    ) -> gpui::Div {
        div()
            .absolute()
            .top(gpui::px(0.0))
            .right(gpui::px(0.0))
            .bottom(gpui::px(0.0))
            .left(gpui::px(312.0))
            .flex()
            .flex_col()
            .bg(rgba(crate::theme::BG_APP))
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(rgba(0xffffff22))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(app_icon(icon, 20.0))
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(title),
                    ),
            )
            .child(
                div().flex_1().flex().items_center().justify_center().child(
                    div()
                        .max_w(gpui::px(420.0))
                        .text_sm()
                        .text_color(rgba(crate::theme::TEXT_MUTED))
                        .text_center()
                        .child(body),
                ),
            )
    }

    fn friends_page(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut peers: Vec<&DirectConversationListItem> = Vec::new();
        for item in &self.direct_conversations {
            if !peers
                .iter()
                .any(|peer| peer.peer_user_id == item.peer_user_id)
            {
                peers.push(item);
            }
        }
        let tab = self.friends_tab;
        let account_avatar = |screen: &HomeScreen, user_id: &str, label: &str| {
            if let Some(image) = screen
                .avatar_files
                .get(user_id)
                .and_then(|fid| screen.avatar_images.get(fid))
            {
                div()
                    .w(gpui::px(32.0))
                    .h(gpui::px(32.0))
                    .rounded_full()
                    .overflow_hidden()
                    .flex_none()
                    .child(
                        gpui::img(gpui::ImageSource::Render(image.clone()))
                            .w(gpui::px(32.0))
                            .h(gpui::px(32.0)),
                    )
                    .into_any_element()
            } else {
                div()
                    .w(gpui::px(32.0))
                    .h(gpui::px(32.0))
                    .rounded_full()
                    .flex_none()
                    .bg(rgba(author_color(user_id)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgba(0xffffffff))
                    .child(div().text_xs().child(avatar_initials(label)))
                    .into_any_element()
            }
        };
        let mut header = div()
            .w_full()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(rgba(0xffffff22))
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(app_icon("users", 20.0))
            .child(
                div()
                    .text_base()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Friends"),
            )
            .child(
                div()
                    .w(gpui::px(1.0))
                    .h(gpui::px(20.0))
                    .bg(rgba(crate::theme::BORDER_STRONG)),
            );
        for (idx, label) in ["Online", "All", "Pending", "Blocked"].iter().enumerate() {
            header = header.child(
                div()
                    .id(format!("friends-tab-{idx}"))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(if tab == idx as u8 {
                        rgba(crate::theme::BG_RAISED)
                    } else {
                        rgba(0x00000000)
                    })
                    .text_sm()
                    .text_color(if tab == idx as u8 {
                        rgba(0xffffffff)
                    } else {
                        rgba(crate::theme::TEXT_MUTED)
                    })
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.friends_tab = idx as u8;
                        cx.notify();
                    }))
                    .child(*label),
            );
        }
        header = header.child(
            div()
                .id("friends-add-toggle")
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .bg(rgba(0x248046ff))
                .text_sm()
                .text_color(rgba(0xffffffff))
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.show_add_friend = !screen.show_add_friend;
                    cx.notify();
                }))
                .child("Add Friend"),
        );
        let mut page = div()
            .absolute()
            .top(gpui::px(0.0))
            .right(gpui::px(0.0))
            .bottom(gpui::px(0.0))
            .left(gpui::px(312.0))
            .flex()
            .flex_col()
            .bg(rgba(crate::theme::BG_APP))
            .child(header);
        if self.show_add_friend {
            page = page.child(
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(self.friends_search_input.clone()))
                    .child(
                        div()
                            .id("friends-add-send")
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0x248046ff))
                            .text_sm()
                            .text_color(rgba(0xffffffff))
                            .on_click(cx.listener(|screen, _, _, cx| screen.add_friend_search(cx)))
                            .child("Send Friend Request"),
                    ),
            );
        }
        let mut body = div().flex().flex_row().flex_1().min_h_0();
        let mut list = div()
            .id("friends-list-scroll")
            .flex_1()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .overflow_y_scroll();
        if self.show_add_friend && !self.search_results.is_empty() {
            for user in &self.search_results {
                let peer = user.clone();
                let peer_name = user.display_name.clone();
                let peer_id = user.id.clone();
                list = list.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .child(account_avatar(self, &peer_id, &user.display_name))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child(user.display_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgba(crate::theme::TEXT_MUTED))
                                        .child(format!("@{}", user.username)),
                                ),
                        )
                        .child(
                            div()
                                .id(format!("friend-message-{}", peer_id))
                                .px_2()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    screen.select_peer(peer.clone(), cx);
                                    screen.show_new_dm = true;
                                    screen.show_friends = false;
                                    cx.notify();
                                }))
                                .child(app_icon("message-plus", 17.0)),
                        )
                        .child(
                            div()
                                .id(format!("friend-add-{}", peer_id))
                                .px_2()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    match auth_api::send_friend_request(
                                        &screen.server_url,
                                        &screen.access_token,
                                        &peer_id,
                                    ) {
                                        Ok(_) => {
                                            screen.status =
                                                format!("Friend request sent to {}", peer_name);
                                            screen.refresh_friends();
                                        }
                                        Err(error) => screen.status = error,
                                    }
                                    cx.notify();
                                }))
                                .child(app_icon("users", 16.0)),
                        ),
                );
            }
        }
        let filtered: Vec<&DirectConversationListItem> = peers
            .iter()
            .copied()
            .filter(|item| match tab {
                0 => self.online_users.contains(&item.peer_user_id),
                2 => false,
                3 => self.blocked_users.contains(&item.peer_user_id),
                _ => true,
            })
            .collect();
        struct FriendRowData {
            id: String,
            username: String,
            display_name: String,
            conversation: Option<DirectConversationListItem>,
        }
        let mut merged: Vec<FriendRowData> = Vec::new();
        if tab != 2 {
            for item in &filtered {
                merged.push(FriendRowData {
                    id: item.peer_user_id.clone(),
                    username: item.peer_username.clone(),
                    display_name: item.peer_display_name.clone(),
                    conversation: Some((*item).clone()),
                });
            }
            if tab != 3 {
                for user in &self.friends_list {
                    let online_ok = tab != 0 || self.online_users.contains(&user.id);
                    if !merged.iter().any(|row| row.id == user.id) && online_ok {
                        merged.push(FriendRowData {
                            id: user.id.clone(),
                            username: user.username.clone(),
                            display_name: user.display_name.clone(),
                            conversation: None,
                        });
                    }
                }
            }
        }
        if tab == 2 {
            if self.friend_requests_incoming.is_empty() {
                list = list.child(
                    div()
                        .p_4()
                        .text_sm()
                        .text_color(rgba(crate::theme::TEXT_MUTED))
                        .child("There are no pending friend requests. Here's where you'll see friend requests."),
                );
            }
            for req in &self.friend_requests_incoming {
                let accept_id = req.id.clone();
                let decline_id = req.id.clone();
                list = list.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .child(account_avatar(self, &req.user.id, &req.user.display_name))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child(req.user.display_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgba(crate::theme::TEXT_MUTED))
                                        .child("Incoming Friend Request"),
                                ),
                        )
                        .child(
                            div()
                                .id(format!("accept-friend-{}", accept_id))
                                .px_2()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    match auth_api::respond_friend_request(
                                        &screen.server_url,
                                        &screen.access_token,
                                        &accept_id,
                                        true,
                                    ) {
                                        Ok(()) => {
                                            screen.status = "Friend request accepted".to_string();
                                            screen.refresh_friends();
                                        }
                                        Err(error) => screen.status = error,
                                    }
                                    cx.notify();
                                }))
                                .child(app_icon("check", 16.0)),
                        )
                        .child(
                            div()
                                .id(format!("decline-friend-{}", decline_id))
                                .px_2()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(rgba(crate::theme::BG_RAISED))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    match auth_api::respond_friend_request(
                                        &screen.server_url,
                                        &screen.access_token,
                                        &decline_id,
                                        false,
                                    ) {
                                        Ok(()) => {
                                            screen.status = "Friend request declined".to_string();
                                            screen.refresh_friends();
                                        }
                                        Err(error) => screen.status = error,
                                    }
                                    cx.notify();
                                }))
                                .child(app_icon("x", 16.0)),
                        ),
                );
            }
            if !self.friend_requests_outgoing.is_empty() {
                list = list.child(
                    div()
                        .px_3()
                        .pt_3()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgba(crate::theme::TEXT_MUTED))
                        .child("OUTGOING FRIEND REQUESTS"),
                );
                for req in &self.friend_requests_outgoing {
                    list = list.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .child(account_avatar(self, &req.user.id, &req.user.display_name))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .child(div().text_sm().child(req.user.display_name.clone()))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgba(crate::theme::TEXT_MUTED))
                                            .child("Pending"),
                                    ),
                            ),
                    );
                }
            }
        } else if merged.is_empty() {
            list = list.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .child("There are no friends here yet."),
            );
        }
        for row_data in &merged {
            let conversation = row_data.conversation.clone();
            let peer_id = row_data.id.clone();
            let peer_username = row_data.username.clone();
            let peer_display = row_data.display_name.clone();
            let click_id = peer_id.clone();
            let click_username = peer_username.clone();
            let click_display = peer_display.clone();
            let online = self.online_users.contains(&peer_id);
            list = list.child(
                div()
                    .id(format!("friend-{}", peer_id))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        if let Some(conv) = conversation.clone() {
                            screen.select_conversation(conv, cx);
                        } else {
                            screen.select_peer(
                                UserSummary {
                                    id: click_id.clone(),
                                    email: String::new(),
                                    username: click_username.clone(),
                                    display_name: click_display.clone(),
                                    avatar_file_id: screen.avatar_files.get(&click_id).cloned(),
                                },
                                cx,
                            );
                            screen.show_new_dm = true;
                            screen.show_friends = false;
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .child(account_avatar(self, &peer_id, &peer_display))
                            .child(
                                div()
                                    .absolute()
                                    .bottom(gpui::px(0.0))
                                    .right(gpui::px(0.0))
                                    .w(gpui::px(10.0))
                                    .h(gpui::px(10.0))
                                    .rounded_full()
                                    .bg(rgba(if online {
                                        crate::theme::SUCCESS
                                    } else {
                                        crate::theme::TEXT_MUTED
                                    }))
                                    .border_2()
                                    .border_color(rgba(crate::theme::BG_APP)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(peer_display.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .child(format!("@{}", peer_username)),
                            ),
                    ),
            );
        }
        let mut active = div().flex().flex_col().gap_1();
        let mut any_online = false;
        for item in &peers {
            if self.online_users.contains(&item.peer_user_id) {
                any_online = true;
                active = active.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .child(account_avatar(
                            self,
                            &item.peer_user_id,
                            &item.peer_display_name,
                        ))
                        .child(div().text_sm().child(item.peer_display_name.clone())),
                );
            }
        }
        let active_col = div()
            .id("friends-active-scroll")
            .w(gpui::px(320.0))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .border_l_1()
            .border_color(rgba(0xffffff22))
            .overflow_y_scroll()
            .child(
                div()
                    .text_base()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Active Now"),
            )
            .child(if any_online {
                active.into_any_element()
            } else {
                div()
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .child("It's quiet for now... When a friend starts an activity like playing a game or hanging out on voice, we'll show it here!")
                    .into_any_element()
            });
        body = body.child(list).child(active_col);
        page.child(body)
    }

    fn refresh_friends(&mut self) {
        if let Ok(friends) = auth_api::list_friends(&self.server_url, &self.access_token) {
            self.friends_list = friends;
        }
        if let Ok(requests) =
            auth_api::list_friend_requests(&self.server_url, &self.access_token, "incoming")
        {
            self.friend_requests_incoming = requests;
        }
        if let Ok(requests) =
            auth_api::list_friend_requests(&self.server_url, &self.access_token, "outgoing")
        {
            self.friend_requests_outgoing = requests;
        }
    }

    fn enter_direct_mode(&mut self, cx: &mut Context<Self>) {
        self.mode = HomeMode::Direct;
        self.show_friends = true;
        self.show_nitro = false;
        self.show_shop = false;
        self.selected_conversation_id = None;
        self.stop_realtime();
        self.refresh_direct_conversations();
        self.refresh_pending_count();
        self.refresh_friends();
        cx.notify();
    }

    fn enter_servers_mode(&mut self, cx: &mut Context<Self>) {
        self.mode = HomeMode::Servers;
        self.stop_realtime();
        if self.selected_channel_id.is_some() {
            self.start_realtime_listener(cx);
        }
        cx.notify();
    }

    fn close_direct_conversation_action(
        &mut self,
        conversation_id: String,
        cx: &mut Context<Self>,
    ) {
        match auth_api::close_direct_conversation(
            &self.server_url,
            &self.access_token,
            &conversation_id,
        ) {
            Ok(()) => {
                if self.selected_conversation_id.as_deref() == Some(conversation_id.as_str()) {
                    self.selected_conversation_id = None;
                    self.direct_group_id = None;
                    self.direct_messages.clear();
                    self.direct_plaintext.clear();
                    self.stop_realtime();
                }
                self.refresh_direct_conversations();
                self.status = "Conversation closed".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn refresh_direct_conversations(&mut self) {
        match auth_api::list_direct_conversations(&self.server_url, &self.access_token) {
            Ok(conversations) => self.direct_conversations = conversations,
            Err(error) => self.status = error,
        }
    }

    fn refresh_pending_count(&mut self) {
        if let Ok(pending) = auth_api::list_pending_welcomes(&self.server_url, &self.access_token) {
            self.pending_welcome_count = pending.len();
        }
    }

    fn search_users(&mut self, cx: &mut Context<Self>) {
        let query = self
            .search_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::search_users(&self.server_url, &self.access_token, &query) {
            Ok(results) => {
                self.status = format!("{} user(s) found", results.len());
                self.search_results = results;
                self.selected_peer = None;
                self.peer_devices.clear();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn select_peer(&mut self, peer: UserSummary, cx: &mut Context<Self>) {
        self.selected_peer = Some(peer.clone());
        if let Some(file_id) = &peer.avatar_file_id {
            self.avatar_files.insert(peer.id.clone(), file_id.clone());
            let file_id = file_id.clone();
            self.fetch_avatar_image(&file_id);
        }
        match auth_api::list_user_devices(&self.server_url, &self.access_token, &peer.id) {
            Ok(devices) => self.peer_devices = devices,
            Err(error) => {
                self.peer_devices.clear();
                self.status = error;
            }
        }
        cx.notify();
    }

    fn device_keys_or_status(&mut self) -> Option<crate::device_keys::DeviceKeyPair> {
        match crate::device_keys::DeviceKeyPair::load_from_keyring() {
            Ok(Some(keys)) => Some(keys),
            Ok(None) => {
                self.status = "device keys are not available on this device".to_string();
                None
            }
            Err(error) => {
                self.status = format!("device keys unavailable: {error}");
                None
            }
        }
    }

    fn start_conversation_with_device(&mut self, device_id: String, cx: &mut Context<Self>) {
        let Some(peer) = self.selected_peer.clone() else {
            return;
        };
        let response = match auth_api::create_direct_conversation(
            &self.server_url,
            &self.access_token,
            &peer.id,
            &device_id,
        ) {
            Ok(response) => response,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        let conversation_id = response.conversation_id.clone();
        if let Some(key_package_b64) = &response.key_package_b64 {
            let Some(keys) = self.device_keys_or_status() else {
                cx.notify();
                return;
            };
            let provider =
                match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
                {
                    Ok(provider) => provider,
                    Err(error) => {
                        self.status = format!("MLS storage unavailable: {error}");
                        cx.notify();
                        return;
                    }
                };
            let (credential, signer) = match crate::mls_keys::credential_and_signer(
                &provider,
                &self.current_user_id,
                &keys,
            ) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
            let peer_key_package = match STANDARD.decode(key_package_b64) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.status = format!("invalid key package from server: {error}");
                    cx.notify();
                    return;
                }
            };
            let (group_id, welcome_bytes, commit_bytes) = match crate::mls_session::establish_direct(
                &provider,
                &credential,
                &signer,
                &peer_key_package,
            ) {
                Ok(result) => result,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
            if let Err(error) = auth_api::store_welcome(
                &self.server_url,
                &self.access_token,
                &conversation_id,
                &peer.id,
                &welcome_bytes,
                &commit_bytes,
            ) {
                self.status = error;
                cx.notify();
                return;
            }
            let mut map = crate::mls_session::load_group_map(&crate::mls_session::group_map_path());
            map.insert(conversation_id.clone(), group_id.clone());
            let _ = crate::mls_session::save_group_map(&crate::mls_session::group_map_path(), &map);
            self.direct_group_id = Some(group_id);
        } else {
            self.direct_group_id =
                crate::mls_session::load_group_map(&crate::mls_session::group_map_path())
                    .get(&conversation_id)
                    .cloned();
        }

        self.selected_conversation_id = Some(conversation_id);
        self.show_friends = false;
        self.show_nitro = false;
        self.show_shop = false;
        self.refresh_direct_conversations();
        self.load_direct_messages();
        self.load_pins();
        self.start_realtime_listener(cx);
        self.status = "Direct conversation started".to_string();
        cx.notify();
    }

    fn join_pending_welcome(&mut self, cx: &mut Context<Self>) {
        let pending = match auth_api::list_pending_welcomes(&self.server_url, &self.access_token) {
            Ok(pending) => pending,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let Some(welcome) = pending.into_iter().next() else {
            self.pending_welcome_count = 0;
            self.status = "No pending conversation to join".to_string();
            cx.notify();
            return;
        };

        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let welcome_bytes = match STANDARD.decode(&welcome.welcome_b64) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("invalid welcome from server: {error}");
                cx.notify();
                return;
            }
        };
        let group_id = match crate::mls_session::join_direct(&provider, &welcome_bytes) {
            Ok(group_id) => group_id,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        if let Err(error) =
            auth_api::mark_welcome_consumed(&self.server_url, &self.access_token, &welcome.id)
        {
            self.status = error;
            cx.notify();
            return;
        }

        let mut map = crate::mls_session::load_group_map(&crate::mls_session::group_map_path());
        map.insert(welcome.conversation_id.clone(), group_id.clone());
        let _ = crate::mls_session::save_group_map(&crate::mls_session::group_map_path(), &map);
        self.direct_group_id = Some(group_id);
        self.selected_conversation_id = Some(welcome.conversation_id);
        self.refresh_direct_conversations();
        self.refresh_pending_count();
        self.load_direct_messages();
        self.start_realtime_listener(cx);
        self.status = "Joined direct conversation".to_string();
        cx.notify();
    }

    fn select_conversation(&mut self, item: DirectConversationListItem, cx: &mut Context<Self>) {
        self.show_friends = false;
        self.show_inbox = false;
        self.show_nitro = false;
        self.show_shop = false;
        self.stash_current_draft(cx);
        self.typing_authors.clear();
        self.replying_to_id = None;
        self.replying_to_preview.clear();
        self.selected_conversation_id = Some(item.conversation_id.clone());
        self.restore_current_draft(cx);
        self.direct_group_id =
            crate::mls_session::load_group_map(&crate::mls_session::group_map_path())
                .get(&item.conversation_id)
                .cloned();
        self.load_direct_messages();
        self.start_realtime_listener(cx);
        cx.notify();
    }

    fn load_direct_messages(&mut self) {
        let Some(conversation_id) = self.selected_conversation_id.clone() else {
            self.direct_messages.clear();
            self.direct_plaintext.clear();
            return;
        };
        self.unread_boundary_ms = self
            .read_positions
            .get(&Self::unread_key("direct", &conversation_id))
            .copied();
        let summaries = match auth_api::list_direct_messages(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            50,
            None,
        ) {
            Ok(summaries) => summaries,
            Err(error) => {
                self.direct_messages.clear();
                self.direct_plaintext.clear();
                self.status = error;
                return;
            }
        };

        let mut plaintext = std::collections::HashMap::new();
        if let Some(group_id) = self.direct_group_id.clone() {
            if let Ok(provider) =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
            {
                if let Ok(commits) =
                    auth_api::list_commits(&self.server_url, &self.access_token, &conversation_id)
                {
                    for commit in &commits {
                        if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                            let _ = crate::mls_session::apply_commit(
                                &provider,
                                &group_id,
                                &commit_bytes,
                            );
                        }
                    }
                }
                for summary in &summaries {
                    let text = STANDARD
                        .decode(&summary.ciphertext_b64)
                        .ok()
                        .and_then(|bytes| {
                            crate::mls_session::decrypt_direct(&provider, &group_id, &bytes).ok()
                        })
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                        .unwrap_or_else(|| "[undecryptable message]".to_string());
                    plaintext.insert(summary.id.clone(), text);
                }
            }
        }
        self.status = format!("{} encrypted message(s)", summaries.len());
        let latest_direct = summaries
            .iter()
            .map(|message| message.created_at_ms)
            .max()
            .unwrap_or(0);
        self.direct_messages = summaries;
        self.direct_messages
            .retain(|message| !self.blocked_users.contains(&message.sender_user_id));
        self.history_exhausted = false;
        self.scroll_to_newest(&self.direct_messages_scroll, self.direct_messages.len());
        {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()).ok();
            let ids: Vec<String> = self
                .direct_messages
                .iter()
                .flat_map(|m| m.attachment_ids.iter().cloned())
                .collect();
            let group_id = self.direct_group_id.clone();
            for file_id in ids {
                self.fetch_attachment_image(provider.as_ref(), group_id.as_deref(), &file_id);
            }
        }
        self.load_reactions_for("direct", &conversation_id);
        self.mark_context_read("direct", &conversation_id, latest_direct);
        self.direct_plaintext = plaintext;
    }

    fn save_direct_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(conversation_id), Some(group_id), Some(message_id)) = (
            self.selected_conversation_id.clone(),
            self.direct_group_id.clone(),
            self.editing_message_id.clone(),
        ) else {
            return;
        };
        let body = self
            .edit_input
            .read_with(cx, |input, _| input.content().to_string());
        if body.trim().is_empty() {
            self.status = "message cannot be empty".to_string();
            cx.notify();
            return;
        }
        let Some(keys) = self.device_keys_or_status() else {
            cx.notify();
            return;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let (_credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &group_id,
            &signer,
            body.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::edit_direct_message(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            &message_id,
            &ciphertext,
        ) {
            Ok(_) => {
                self.editing_message_id = None;
                self.direct_plaintext.insert(message_id, body);
                self.status = "Message edited".to_string();
                self.load_direct_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_direct_message_action(&mut self, message_id: String, cx: &mut Context<Self>) {
        let Some(conversation_id) = self.selected_conversation_id.clone() else {
            return;
        };
        match auth_api::delete_direct_message(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            &message_id,
        ) {
            Ok(()) => {
                self.status = "Message deleted".to_string();
                self.load_direct_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn send_direct_message(&mut self, cx: &mut Context<Self>) {
        let (Some(conversation_id), Some(group_id)) = (
            self.selected_conversation_id.clone(),
            self.direct_group_id.clone(),
        ) else {
            self.status = "select a direct conversation first".to_string();
            cx.notify();
            return;
        };
        let body = self
            .dm_composer
            .read_with(cx, |input, _| input.content().to_string());
        if body.trim().is_empty() {
            return;
        }
        let Some(keys) = self.device_keys_or_status() else {
            cx.notify();
            return;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let (_credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &group_id,
            &signer,
            body.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let mls_group = self.direct_group_id.clone();
        let attachment_ids = match self.prepare_attachment_upload(cx, mls_group.as_deref()) {
            Ok(ids) => ids,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::send_direct_message_with_attachments(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            &ciphertext,
            &attachment_ids,
            self.replying_to_id.as_deref(),
        ) {
            Ok(sent) => {
                self.replying_to_id = None;
                self.replying_to_preview.clear();
                self.direct_plaintext.insert(sent.id.clone(), body);
                self.direct_messages.insert(0, sent);
                self.scroll_to_newest(&self.direct_messages_scroll, self.direct_messages.len());
                self.dm_composer.update(cx, |input, _| input.clear());
                self.clear_current_draft();
                self.status = "Message sent".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn add_another_device(&mut self, cx: &mut Context<Self>) {
        let (Some(conversation_id), Some(group_id)) = (
            self.selected_conversation_id.clone(),
            self.direct_group_id.clone(),
        ) else {
            self.status = "select a direct conversation first".to_string();
            cx.notify();
            return;
        };

        let devices = match auth_api::list_devices(&self.server_url, &self.access_token) {
            Ok(devices) => devices,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let Some(other_device) = devices
            .iter()
            .find(|device| device.id != self.current_device_id && !device.revoked)
        else {
            self.status = "no other device is registered for this account".to_string();
            cx.notify();
            return;
        };

        let key_package = match auth_api::fetch_next_key_package(
            &self.server_url,
            &self.access_token,
            &other_device.id,
        ) {
            Ok(response) => match STANDARD.decode(&response.key_package_b64) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.status = format!("invalid key package from server: {error}");
                    cx.notify();
                    return;
                }
            },
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        let Some(keys) = self.device_keys_or_status() else {
            cx.notify();
            return;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let (_credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let (welcome_bytes, commit_bytes) = match crate::mls_session::add_device_to_group(
            &provider,
            &group_id,
            &signer,
            &key_package,
        ) {
            Ok(result) => result,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        if let Err(error) = auth_api::store_welcome(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            &self.current_user_id,
            &welcome_bytes,
            &commit_bytes,
        ) {
            self.status = error;
            cx.notify();
            return;
        }
        if let Err(error) = auth_api::store_commit(
            &self.server_url,
            &self.access_token,
            &conversation_id,
            &commit_bytes,
        ) {
            self.status = error;
            cx.notify();
            return;
        }

        self.status = "Second device invited - join it from the other device".to_string();
        cx.notify();
    }

    fn enter_groups_mode(&mut self, cx: &mut Context<Self>) {
        self.mode = HomeMode::Groups;
        self.stop_realtime();
        self.refresh_groups();
        self.refresh_pending_group_count();
        if self.selected_group_id.is_some() {
            self.start_realtime_listener(cx);
        }
        cx.notify();
    }

    fn refresh_groups(&mut self) {
        match auth_api::list_groups(&self.server_url, &self.access_token) {
            Ok(groups) => self.groups = groups,
            Err(error) => self.status = error,
        }
    }

    fn refresh_pending_group_count(&mut self) {
        if let Ok(pending) =
            auth_api::list_pending_group_welcomes(&self.server_url, &self.access_token)
        {
            self.pending_group_count = pending.len();
        }
    }

    fn current_signer(
        &mut self,
        provider: &crate::mls_keys::MlsProvider,
    ) -> Option<openmls_basic_credential::SignatureKeyPair> {
        let keys = self.device_keys_or_status()?;
        match crate::mls_keys::credential_and_signer(provider, &self.current_user_id, &keys) {
            Ok((_credential, signer)) => Some(signer),
            Err(error) => {
                self.status = error;
                None
            }
        }
    }

    fn create_group_from_form(&mut self, cx: &mut Context<Self>) {
        let name = self
            .group_name_input
            .read_with(cx, |input, _| input.content().to_string());
        let members_raw = self
            .group_members_input
            .read_with(cx, |input, _| input.content().to_string());
        let member_ids: Vec<String> = members_raw
            .split(',')
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect();

        let summary = match auth_api::create_group(
            &self.server_url,
            &self.access_token,
            &name,
            &member_ids,
        ) {
            Ok(summary) => summary,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        // Fetch one KeyPackage per member device and establish the MLS group.
        let mut key_packages: Vec<(String, Vec<u8>)> = Vec::new();
        for member_id in &member_ids {
            let devices = match auth_api::list_user_devices(
                &self.server_url,
                &self.access_token,
                member_id,
            ) {
                Ok(devices) => devices,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
            let Some(device) = devices.iter().find(|device| !device.revoked) else {
                self.status = format!("user {member_id} has no active device");
                cx.notify();
                return;
            };
            let package = match auth_api::fetch_next_key_package(
                &self.server_url,
                &self.access_token,
                &device.id,
            ) {
                Ok(response) => match STANDARD.decode(&response.key_package_b64) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        self.status = format!("invalid key package from server: {error}");
                        cx.notify();
                        return;
                    }
                },
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
            key_packages.push((member_id.clone(), package));
        }

        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let Some(keys) = self.device_keys_or_status() else {
            cx.notify();
            return;
        };
        let (credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let kp_refs: Vec<&[u8]> = key_packages
            .iter()
            .map(|(_, bytes)| bytes.as_slice())
            .collect();
        let (group_mls_id, welcome_bytes, commit_bytes) =
            match crate::mls_session::establish_group(&provider, &credential, &signer, &kp_refs) {
                Ok(result) => result,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };

        if !welcome_bytes.is_empty() {
            for (member_id, _) in &key_packages {
                if let Err(error) = auth_api::store_group_welcome(
                    &self.server_url,
                    &self.access_token,
                    &summary.id,
                    member_id,
                    &welcome_bytes,
                    &commit_bytes,
                ) {
                    self.status = error;
                    cx.notify();
                    return;
                }
            }
            if let Err(error) = auth_api::store_group_commit(
                &self.server_url,
                &self.access_token,
                &summary.id,
                &commit_bytes,
            ) {
                self.status = error;
                cx.notify();
                return;
            }
        }

        let mut map = crate::mls_session::load_group_map(&crate::mls_session::group_map_path());
        map.insert(summary.id.clone(), group_mls_id.clone());
        let _ = crate::mls_session::save_group_map(&crate::mls_session::group_map_path(), &map);

        self.group_name_input.update(cx, |input, _| input.clear());
        self.group_members_input
            .update(cx, |input, _| input.clear());
        self.group_mls_id = Some(group_mls_id);
        self.selected_group_id = Some(summary.id.clone());
        self.refresh_groups();
        self.select_group(summary, cx);
        self.status = "Group created".to_string();
        cx.notify();
    }

    fn select_group(&mut self, summary: GroupSummary, cx: &mut Context<Self>) {
        self.stash_current_draft(cx);
        self.typing_authors.clear();
        self.replying_to_id = None;
        self.replying_to_preview.clear();
        self.selected_group_id = Some(summary.id.clone());
        self.restore_current_draft(cx);
        self.group_mls_id =
            crate::mls_session::load_group_map(&crate::mls_session::group_map_path())
                .get(&summary.id)
                .cloned();
        if let Ok(members) =
            auth_api::list_group_members(&self.server_url, &self.access_token, &summary.id)
        {
            for member in &members {
                match &member.avatar_file_id {
                    Some(file_id) => {
                        self.avatar_files
                            .insert(member.user_id.clone(), file_id.clone());
                    }
                    None => {
                        self.avatar_files.remove(&member.user_id);
                    }
                }
            }
            self.group_members = members;
            self.load_avatar_images();
        }
        self.load_group_messages();
        self.load_pins();
        self.start_realtime_listener(cx);
        cx.notify();
    }

    fn load_group_messages(&mut self) {
        let Some(group_id) = self.selected_group_id.clone() else {
            self.group_messages.clear();
            self.group_plaintext.clear();
            return;
        };
        self.unread_boundary_ms = self
            .read_positions
            .get(&Self::unread_key("group", &group_id))
            .copied();
        let summaries = match auth_api::list_group_messages(
            &self.server_url,
            &self.access_token,
            &group_id,
            50,
            None,
        ) {
            Ok(summaries) => summaries,
            Err(error) => {
                self.group_messages.clear();
                self.group_plaintext.clear();
                self.status = error;
                return;
            }
        };

        let mut plaintext = std::collections::HashMap::new();
        if let Some(group_mls_id) = self.group_mls_id.clone() {
            if let Ok(provider) =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path())
            {
                if let Ok(commits) =
                    auth_api::list_group_commits(&self.server_url, &self.access_token, &group_id)
                {
                    for commit in &commits {
                        if let Ok(commit_bytes) = STANDARD.decode(&commit.commit_b64) {
                            let _ = crate::mls_session::apply_commit(
                                &provider,
                                &group_mls_id,
                                &commit_bytes,
                            );
                        }
                    }
                }
                for summary in &summaries {
                    let text = STANDARD
                        .decode(&summary.ciphertext_b64)
                        .ok()
                        .and_then(|bytes| {
                            crate::mls_session::decrypt_direct(&provider, &group_mls_id, &bytes)
                                .ok()
                        })
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                        .unwrap_or_else(|| "[undecryptable message]".to_string());
                    plaintext.insert(summary.id.clone(), text);
                }
            }
        }
        self.status = format!("{} encrypted group message(s)", summaries.len());
        let latest_group = summaries
            .iter()
            .map(|message| message.created_at_ms)
            .max()
            .unwrap_or(0);
        self.group_messages = summaries;
        self.group_messages
            .retain(|message| !self.blocked_users.contains(&message.sender_user_id));
        self.history_exhausted = false;
        self.scroll_to_newest(&self.group_messages_scroll, self.group_messages.len());
        {
            let provider =
                crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()).ok();
            let ids: Vec<String> = self
                .group_messages
                .iter()
                .flat_map(|m| m.attachment_ids.iter().cloned())
                .collect();
            let group_id = self.group_mls_id.clone();
            for file_id in ids {
                self.fetch_attachment_image(provider.as_ref(), group_id.as_deref(), &file_id);
            }
        }
        self.load_reactions_for("group", &group_id);
        self.mark_context_read("group", &group_id, latest_group);
        self.group_plaintext = plaintext;
    }

    fn save_group_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(group_id), Some(mls_id), Some(message_id)) = (
            self.selected_group_id.clone(),
            self.group_mls_id.clone(),
            self.editing_message_id.clone(),
        ) else {
            return;
        };
        let body = self
            .edit_input
            .read_with(cx, |input, _| input.content().to_string());
        if body.trim().is_empty() {
            self.status = "message cannot be empty".to_string();
            cx.notify();
            return;
        }
        let Some(keys) = self.device_keys_or_status() else {
            cx.notify();
            return;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let (_credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &mls_id,
            &signer,
            body.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::edit_group_message(
            &self.server_url,
            &self.access_token,
            &group_id,
            &message_id,
            &ciphertext,
        ) {
            Ok(_) => {
                self.editing_message_id = None;
                self.group_plaintext.insert(message_id, body);
                self.status = "Message edited".to_string();
                self.load_group_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_group_message_action(&mut self, message_id: String, cx: &mut Context<Self>) {
        let Some(group_id) = self.selected_group_id.clone() else {
            return;
        };
        match auth_api::delete_group_message(
            &self.server_url,
            &self.access_token,
            &group_id,
            &message_id,
        ) {
            Ok(()) => {
                self.status = "Message deleted".to_string();
                self.load_group_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn send_current_group_message(&mut self, cx: &mut Context<Self>) {
        let (Some(group_id), Some(group_mls_id)) =
            (self.selected_group_id.clone(), self.group_mls_id.clone())
        else {
            self.status = "select a group first".to_string();
            cx.notify();
            return;
        };
        let body = self
            .group_composer
            .read_with(cx, |input, _| input.content().to_string());
        if body.trim().is_empty() {
            return;
        }
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let Some(signer) = self.current_signer(&provider) else {
            cx.notify();
            return;
        };
        let ciphertext = match crate::mls_session::encrypt_direct(
            &provider,
            &group_mls_id,
            &signer,
            body.as_bytes(),
        ) {
            Ok(ciphertext) => ciphertext,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let mls_group = self.group_mls_id.clone();
        let attachment_ids = match self.prepare_attachment_upload(cx, mls_group.as_deref()) {
            Ok(ids) => ids,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        match auth_api::send_group_message_with_attachments(
            &self.server_url,
            &self.access_token,
            &group_id,
            &ciphertext,
            &attachment_ids,
            self.replying_to_id.as_deref(),
        ) {
            Ok(sent) => {
                self.replying_to_id = None;
                self.replying_to_preview.clear();
                self.group_plaintext.insert(sent.id.clone(), body);
                self.group_messages.insert(0, sent);
                self.scroll_to_newest(&self.group_messages_scroll, self.group_messages.len());
                self.group_composer.update(cx, |input, _| input.clear());
                self.clear_current_draft();
                self.status = "Message sent".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn join_pending_group(&mut self, cx: &mut Context<Self>) {
        let pending =
            match auth_api::list_pending_group_welcomes(&self.server_url, &self.access_token) {
                Ok(pending) => pending,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let Some(welcome) = pending.into_iter().next() else {
            self.pending_group_count = 0;
            self.status = "No pending group invitation".to_string();
            cx.notify();
            return;
        };

        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let welcome_bytes = match STANDARD.decode(&welcome.welcome_b64) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("invalid welcome from server: {error}");
                cx.notify();
                return;
            }
        };
        let group_mls_id = match crate::mls_session::join_direct(&provider, &welcome_bytes) {
            Ok(group_id) => group_id,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        if let Err(error) =
            auth_api::mark_group_welcome_consumed(&self.server_url, &self.access_token, &welcome.id)
        {
            self.status = error;
            cx.notify();
            return;
        }

        let mut map = crate::mls_session::load_group_map(&crate::mls_session::group_map_path());
        map.insert(welcome.conversation_id.clone(), group_mls_id);
        let _ = crate::mls_session::save_group_map(&crate::mls_session::group_map_path(), &map);

        self.refresh_groups();
        self.refresh_pending_group_count();
        if let Some(summary) = self
            .groups
            .iter()
            .find(|group| group.id == welcome.conversation_id)
            .cloned()
        {
            self.select_group(summary, cx);
        }
        self.status = "Joined group conversation".to_string();
        cx.notify();
    }

    fn add_member_to_selected_group(&mut self, cx: &mut Context<Self>) {
        let (Some(group_id), Some(group_mls_id)) =
            (self.selected_group_id.clone(), self.group_mls_id.clone())
        else {
            self.status = "select a group first".to_string();
            cx.notify();
            return;
        };
        let new_user_id = self
            .group_new_member_input
            .read_with(cx, |input, _| input.content().to_string());
        let new_user_id = new_user_id.trim().to_string();
        if new_user_id.is_empty() {
            return;
        }

        let devices =
            match auth_api::list_user_devices(&self.server_url, &self.access_token, &new_user_id) {
                Ok(devices) => devices,
                Err(error) => {
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let Some(device) = devices.iter().find(|device| !device.revoked) else {
            self.status = "that user has no active device".to_string();
            cx.notify();
            return;
        };
        let key_package = match auth_api::fetch_next_key_package(
            &self.server_url,
            &self.access_token,
            &device.id,
        ) {
            Ok(response) => match STANDARD.decode(&response.key_package_b64) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.status = format!("invalid key package from server: {error}");
                    cx.notify();
                    return;
                }
            },
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let Some(signer) = self.current_signer(&provider) else {
            cx.notify();
            return;
        };
        let (welcome_bytes, commit_bytes) = match crate::mls_session::add_member_to_group(
            &provider,
            &group_mls_id,
            &signer,
            &key_package,
        ) {
            Ok(result) => result,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };

        if let Err(error) = auth_api::add_group_member(
            &self.server_url,
            &self.access_token,
            &group_id,
            &new_user_id,
        ) {
            self.status = error;
            cx.notify();
            return;
        }
        if let Err(error) = auth_api::store_group_welcome(
            &self.server_url,
            &self.access_token,
            &group_id,
            &new_user_id,
            &welcome_bytes,
            &commit_bytes,
        ) {
            self.status = error;
            cx.notify();
            return;
        }
        if let Err(error) = auth_api::store_group_commit(
            &self.server_url,
            &self.access_token,
            &group_id,
            &commit_bytes,
        ) {
            self.status = error;
            cx.notify();
            return;
        }

        self.group_new_member_input
            .update(cx, |input, _| input.clear());
        if let Ok(members) =
            auth_api::list_group_members(&self.server_url, &self.access_token, &group_id)
        {
            self.group_members = members;
        }
        self.status = "Member added".to_string();
        cx.notify();
    }

    fn close_group_action(&mut self, group_id: String, cx: &mut Context<Self>) {
        match auth_api::close_group(&self.server_url, &self.access_token, &group_id) {
            Ok(()) => {
                if self.selected_group_id.as_deref() == Some(group_id.as_str()) {
                    self.selected_group_id = None;
                    self.group_mls_id = None;
                    self.group_members.clear();
                    self.group_messages.clear();
                    self.group_plaintext.clear();
                    self.stop_realtime();
                }
                self.refresh_groups();
                self.status = "Group closed".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn rename_selected_group(&mut self, cx: &mut Context<Self>) {
        let Some(group_id) = self.selected_group_id.clone() else {
            self.status = "select a group first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .rename_group_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::rename_group(&self.server_url, &self.access_token, &group_id, &name) {
            Ok(renamed) => {
                if let Some(group) = self.groups.iter_mut().find(|g| g.id == renamed.id) {
                    *group = renamed;
                }
                self.rename_group_input.update(cx, |input, _| input.clear());
                self.status = "Group renamed".to_string();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn remove_member_from_selected_group(&mut self, user_id: String, cx: &mut Context<Self>) {
        let (Some(group_id), Some(group_mls_id)) =
            (self.selected_group_id.clone(), self.group_mls_id.clone())
        else {
            return;
        };
        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    cx.notify();
                    return;
                }
            };
        let Some(signer) = self.current_signer(&provider) else {
            cx.notify();
            return;
        };
        let leaf_index = match crate::mls_session::member_leaf_index(
            &provider,
            &group_mls_id,
            user_id.as_bytes(),
        ) {
            Ok(index) => index,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let commit_bytes = match crate::mls_session::remove_member_from_group(
            &provider,
            &group_mls_id,
            &signer,
            leaf_index,
        ) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        if let Err(error) =
            auth_api::remove_group_member(&self.server_url, &self.access_token, &group_id, &user_id)
        {
            self.status = error;
            cx.notify();
            return;
        }
        if let Err(error) = auth_api::store_group_commit(
            &self.server_url,
            &self.access_token,
            &group_id,
            &commit_bytes,
        ) {
            self.status = error;
            cx.notify();
            return;
        }

        if user_id == self.current_user_id {
            self.selected_group_id = None;
            self.group_mls_id = None;
            self.group_members.clear();
            self.group_messages.clear();
            self.group_plaintext.clear();
            self.stop_realtime();
            self.refresh_groups();
            self.status = "You left the group".to_string();
            cx.notify();
            return;
        }
        if let Ok(members) =
            auth_api::list_group_members(&self.server_url, &self.access_token, &group_id)
        {
            self.group_members = members;
        }
        self.load_group_messages();
        self.status = "Member removed".to_string();
        cx.notify();
    }

    fn sync_encrypted_channel(&mut self, server_id: &str, channel_id: &str) {
        let Some(group_mls_id) = self.channel_mls_id.clone() else {
            return;
        };
        let members = match auth_api::list_accessible_channel_members(
            &self.server_url,
            &self.access_token,
            server_id,
            channel_id,
        ) {
            Ok(members) => members,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        let desired: Vec<String> = members
            .iter()
            .map(|member| member.user_id.clone())
            .collect();

        let provider =
            match crate::mls_keys::MlsProvider::open(&crate::mls_keys::default_provider_path()) {
                Ok(provider) => provider,
                Err(error) => {
                    self.status = format!("MLS storage unavailable: {error}");
                    return;
                }
            };

        let mut key_packages = std::collections::HashMap::new();
        for member in &members {
            if member.user_id == self.current_user_id {
                continue;
            }
            if crate::mls_session::member_leaf_index(
                &provider,
                &group_mls_id,
                member.user_id.as_bytes(),
            )
            .is_ok()
            {
                continue;
            }
            let devices = match auth_api::list_user_devices(
                &self.server_url,
                &self.access_token,
                &member.user_id,
            ) {
                Ok(devices) => devices,
                Err(error) => {
                    self.status = error;
                    return;
                }
            };
            let Some(device) = devices.iter().find(|device| !device.revoked) else {
                continue;
            };
            match auth_api::fetch_next_key_package(&self.server_url, &self.access_token, &device.id)
            {
                Ok(response) => {
                    if let Ok(bytes) = STANDARD.decode(&response.key_package_b64) {
                        key_packages.insert(member.user_id.clone(), bytes);
                    }
                }
                Err(error) => {
                    self.status = error;
                    return;
                }
            }
        }

        let Some(keys) = self.device_keys_or_status() else {
            return;
        };
        let (_credential, signer) =
            match crate::mls_keys::credential_and_signer(&provider, &self.current_user_id, &keys) {
                Ok(pair) => pair,
                Err(error) => {
                    self.status = error;
                    return;
                }
            };
        let outcome = match crate::mls_session::sync_group_membership(
            &provider,
            &group_mls_id,
            &signer,
            &desired,
            &key_packages,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.status = error;
                return;
            }
        };

        let last_commit: &[u8] = outcome.commits.last().map(Vec::as_slice).unwrap_or(&[]);
        for (user_id, welcome_bytes) in &outcome.welcomes {
            if let Err(error) = auth_api::store_channel_welcome(
                &self.server_url,
                &self.access_token,
                server_id,
                channel_id,
                user_id,
                welcome_bytes,
                last_commit,
            ) {
                self.status = error;
                return;
            }
        }
        for commit in &outcome.commits {
            if let Err(error) = auth_api::store_channel_commit(
                &self.server_url,
                &self.access_token,
                server_id,
                channel_id,
                commit,
            ) {
                self.status = error;
                return;
            }
        }
        if !outcome.welcomes.is_empty() || !outcome.commits.is_empty() {
            self.status = "Channel membership synchronized".to_string();
        }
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
        let slowmode_raw = self
            .create_slowmode_input
            .read_with(cx, |input, _| input.content().to_string());
        let slowmode_seconds = if slowmode_raw.trim().is_empty() {
            0
        } else {
            match slowmode_raw.trim().parse::<i32>() {
                Ok(value) => value,
                Err(_) => {
                    self.status = "slowmode must be a whole number of seconds".to_string();
                    cx.notify();
                    return;
                }
            }
        };
        match auth_api::create_channel_full(
            &self.server_url,
            &self.access_token,
            &server_id,
            &name,
            self.private_channel,
            if self.forum_channel { "forum" } else { "text" },
            slowmode_seconds,
        ) {
            Ok(created) => {
                self.new_channel_name.update(cx, |input, _| input.clear());
                self.show_new_channel = false;
                if let Some(category_id) = self.new_channel_category_id.take() {
                    let _ = auth_api::assign_channel_category(
                        &self.server_url,
                        &self.access_token,
                        &server_id,
                        &created.id,
                        Some(&category_id),
                    );
                }
                if self.selected_server_encrypted()
                    && !self.establish_encrypted_channel(&server_id, &created.id)
                {
                    cx.notify();
                    return;
                }
                self.load_channels();
                self.status = format!("Created #{}", created.name);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn upload_server_icon(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let path = self
            .server_icon_path_input
            .read_with(cx, |input, _| input.content().to_string());
        let path = path.trim().to_string();
        if path.is_empty() {
            self.status = "enter a server icon file path first".to_string();
            cx.notify();
            return;
        }
        let outcome = (|| -> Result<String, String> {
            let bytes = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
            if bytes.len() > 2_000_000 {
                return Err("icon file is larger than 2 MB".to_string());
            }
            let filename = std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "icon.png".to_string());
            let content_type = guess_content_type(&path).to_string();
            let presigned = auth_api::presign_server_icon(
                &self.server_url,
                &self.access_token,
                &server_id,
                &filename,
                &content_type,
                bytes.len() as i64,
            )?;
            auth_api::upload_presigned(&presigned.upload_url, &content_type, &bytes)?;
            Ok(presigned.file_id)
        })();
        match outcome {
            Ok(file_id) => {
                match auth_api::complete_server_icon(
                    &self.server_url,
                    &self.access_token,
                    &server_id,
                    &file_id,
                ) {
                    Ok(_) => {
                        self.status = "Server icon updated".to_string();
                        self.refresh_servers();
                    }
                    Err(error) => self.status = error,
                }
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn rename_selected_server(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        let name = self
            .server_name_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::rename_server(&self.server_url, &self.access_token, &server_id, &name) {
            Ok(server) => {
                self.status = format!("Server renamed to {}", server.name);
                self.refresh_servers();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_selected_server(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::delete_server(&self.server_url, &self.access_token, &server_id) {
            Ok(()) => {
                self.selected_server_id = None;
                self.selected_channel_id = None;
                self.channels.clear();
                self.server_members.clear();
                self.messages.clear();
                self.status = "Server deleted".to_string();
                self.refresh_servers();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn selected_channel_locked(&self) -> bool {
        let Some(channel_id) = self.selected_channel_id.as_deref() else {
            return false;
        };
        self.channels
            .iter()
            .chain(self.threads.iter())
            .find(|channel| channel.id == channel_id)
            .map(|channel| channel.locked)
            .unwrap_or(false)
    }

    fn toggle_selected_channel_lock(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let target = !self.selected_channel_locked();
        match auth_api::set_channel_lock(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            target,
        ) {
            Ok(applied) => {
                for channel in self.channels.iter_mut().chain(self.threads.iter_mut()) {
                    if channel.id == channel_id {
                        channel.locked = applied;
                    }
                }
                self.status = if applied {
                    "Channel locked".to_string()
                } else {
                    "Channel unlocked".to_string()
                };
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn set_selected_channel_slowmode(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let raw = self
            .slowmode_input
            .read_with(cx, |input, _| input.content().to_string());
        let Ok(seconds) = raw.trim().parse::<i32>() else {
            self.status = "slowmode must be a whole number of seconds".to_string();
            cx.notify();
            return;
        };
        match auth_api::set_slowmode(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            seconds,
        ) {
            Ok(applied) => {
                self.status = if applied == 0 {
                    "Slowmode off".to_string()
                } else {
                    format!("Slowmode set to {applied}s")
                };
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn set_selected_channel_topic(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let topic = self
            .channel_topic_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::set_channel_topic(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &topic,
        ) {
            Ok(_) => {
                self.status = "Channel topic updated".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn rename_selected_channel(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .rename_channel_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::rename_channel(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &name,
        ) {
            Ok(channel) => {
                self.status = format!("Channel renamed to {}", channel.name);
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_selected_channel(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        match auth_api::delete_channel(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(()) => {
                self.selected_channel_id = None;
                self.messages.clear();
                self.encrypted_messages.clear();
                self.status = "Channel deleted".to_string();
                self.load_channels();
                self.load_messages();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn load_channel_members(&mut self) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.channel_members.clear();
            return;
        };
        match auth_api::list_channel_members(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
        ) {
            Ok(members) => self.channel_members = members,
            Err(_) => self.channel_members.clear(),
        }
    }

    fn revoke_channel_access_action(&mut self, user_id: String, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            return;
        };
        match auth_api::remove_channel_member(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            &user_id,
        ) {
            Ok(()) => {
                self.status = "Access revoked".to_string();
                self.load_channel_members();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn grant_channel_access(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let user_id = self
            .channel_member_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::add_channel_member(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            user_id.trim(),
        ) {
            Ok(()) => {
                self.channel_member_input
                    .update(cx, |input, _| input.clear());
                self.status = "Access granted".to_string();
                self.load_channel_members();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn create_role_with_permissions(&mut self, permissions: i64, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .role_name_input
            .read_with(cx, |input, _| input.content().to_string());
        let color_raw = self
            .role_color_input
            .read_with(cx, |input, _| input.content().to_string());
        let color_hex = color_raw.trim().trim_start_matches('#');
        let color: Option<u32> = if color_hex.is_empty() {
            None
        } else {
            match u32::from_str_radix(color_hex, 16) {
                Ok(value) if value <= 0x00ff_ffff => Some(value),
                _ => {
                    self.status = "role color must be a hex RGB value like 57f287".to_string();
                    cx.notify();
                    return;
                }
            }
        };
        match auth_api::create_role(
            &self.server_url,
            &self.access_token,
            &server_id,
            name.trim(),
            permissions,
            color,
        ) {
            Ok(created) => {
                self.role_name_input.update(cx, |input, _| input.clear());
                self.load_channels();
                self.status = format!("Created role {}", created.name);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn assign_role_to_member(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let user_id = self
            .channel_member_input
            .read_with(cx, |input, _| input.content().to_string());
        let role_id = self
            .role_id_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::assign_role(
            &self.server_url,
            &self.access_token,
            &server_id,
            user_id.trim(),
            role_id.trim(),
        ) {
            Ok(()) => self.status = "Role assigned".to_string(),
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn rename_category_action(&mut self, category_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        let name = self
            .rename_category_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::update_category(
            &self.server_url,
            &self.access_token,
            &server_id,
            &category_id,
            &name,
        ) {
            Ok(_) => {
                self.status = "Category renamed".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_category_action(&mut self, category_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::delete_category(
            &self.server_url,
            &self.access_token,
            &server_id,
            &category_id,
        ) {
            Ok(()) => {
                self.collapsed_categories.remove(&category_id);
                self.status = "Category deleted".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn rename_role_action(&mut self, role_id: String, permissions: i64, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        let name = self
            .rename_role_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::update_role(
            &self.server_url,
            &self.access_token,
            &server_id,
            &role_id,
            &name,
            permissions,
        ) {
            Ok(_) => {
                self.status = "Role renamed".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn delete_role_action(&mut self, role_id: String, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            return;
        };
        match auth_api::delete_role(&self.server_url, &self.access_token, &server_id, &role_id) {
            Ok(()) => {
                self.status = "Role deleted".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn assign_selected_channel_category(
        &mut self,
        category_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        match auth_api::assign_channel_category(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            category_id.as_deref(),
        ) {
            Ok(_) => {
                self.status = "Channel moved".to_string();
                self.load_channels();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn remove_role_from_member_action(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let user_id = self
            .channel_member_input
            .read_with(cx, |input, _| input.content().to_string());
        let role_id = self
            .role_id_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::remove_role_from_member(
            &self.server_url,
            &self.access_token,
            &server_id,
            user_id.trim(),
            role_id.trim(),
        ) {
            Ok(()) => self.status = "Role removed from member".to_string(),
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn revoke_role_from_channel_action(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let role_id = self
            .role_id_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::revoke_channel_role(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            role_id.trim(),
        ) {
            Ok(()) => self.status = "Role revoked from channel".to_string(),
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn assign_tag_to_selected_topic(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let Some(topic_id) = self.selected_channel_id.clone() else {
            self.status = "open a forum thread first".to_string();
            cx.notify();
            return;
        };
        let Some(forum_id) = self
            .threads
            .iter()
            .find(|thread| thread.id == topic_id)
            .and_then(|thread| thread.parent_id.clone())
        else {
            self.status = "open a forum thread first".to_string();
            cx.notify();
            return;
        };
        let tag_id = self
            .forum_tag_id_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::assign_forum_tag(
            &self.server_url,
            &self.access_token,
            &server_id,
            &forum_id,
            &topic_id,
            tag_id.trim(),
        ) {
            Ok(()) => {
                self.status = "Tag added to thread".to_string();
                self.load_threads();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn grant_role_to_channel(&mut self, cx: &mut Context<Self>) {
        let (Some(server_id), Some(channel_id)) = (
            self.selected_server_id.clone(),
            self.selected_channel_id.clone(),
        ) else {
            self.status = "select a channel first".to_string();
            cx.notify();
            return;
        };
        let role_id = self
            .role_id_input
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::grant_channel_role(
            &self.server_url,
            &self.access_token,
            &server_id,
            &channel_id,
            role_id.trim(),
        ) {
            Ok(()) => self.status = "Role granted to channel".to_string(),
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn create_category(&mut self, cx: &mut Context<Self>) {
        let Some(server_id) = self.selected_server_id.clone() else {
            self.status = "select a server first".to_string();
            cx.notify();
            return;
        };
        let name = self
            .new_category_name
            .read_with(cx, |input, _| input.content().to_string());
        match auth_api::create_category(&self.server_url, &self.access_token, &server_id, &name) {
            Ok(created) => {
                self.new_category_name.update(cx, |input, _| input.clear());
                self.show_new_category = false;
                self.load_channels();
                self.status = format!("Created category {}", created.name);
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
                self.load_invites();
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }
}

fn make_thumbnail(bytes: &[u8], max_dim: u32) -> Result<std::sync::Arc<gpui::RenderImage>, String> {
    let decoded =
        image::load_from_memory(bytes).map_err(|error| format!("invalid image: {error}"))?;
    let thumb = decoded.thumbnail(max_dim, max_dim);
    let frame = image::Frame::new(thumb.to_rgba8());
    Ok(std::sync::Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(frame, 1),
    )))
}

/// Stable per-author accent color used for avatars and usernames.
pub fn author_color(author_id: &str) -> u32 {
    const PALETTE: [u32; 8] = [
        0x8b9cf5, 0x57f287, 0xfee75c, 0xf47fff, 0xeb459e, 0xb47feb, 0xf39c4a, 0x5bc8f5,
    ];
    let hash: u32 = author_id.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    (PALETTE[(hash % PALETTE.len() as u32) as usize] << 8) | 0xff
}

fn avatar_initials(label: &str) -> String {
    let initials: String = label
        .split_whitespace()
        .take(2)
        .filter_map(|word| word.chars().next())
        .collect();
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials.to_uppercase()
    }
}

/// Circular avatar with the author's initials, Discord-style.
fn avatar_circle(author_id: &str, label: &str) -> gpui::Div {
    div()
        .w(gpui::px(40.0))
        .h(gpui::px(40.0))
        .rounded_full()
        .bg(rgba(author_color(author_id)))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgba(0xffffffff))
        .child(div().text_sm().child(avatar_initials(label)))
}

/// Discord-style grouping: consecutive messages from the same author within
/// five minutes collapse under one header (unless they are replies).
fn should_group(
    previous_author: &str,
    previous_ms: i64,
    author: &str,
    at_ms: i64,
    has_reply: bool,
) -> bool {
    !has_reply
        && previous_author == author
        && at_ms >= previous_ms
        && at_ms - previous_ms < 5 * 60 * 1000
}

fn is_continuation(
    previous: &discord_core::messages::MessageSummary,
    message: &discord_core::messages::MessageSummary,
) -> bool {
    should_group(
        &previous.author_id,
        previous.created_at_ms,
        &message.author_id,
        message.created_at_ms,
        message.reply_to_id.is_some(),
    )
}

struct TooltipText(String);

impl Render for TooltipText {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgba(crate::theme::BG_RAISED))
            .text_xs()
            .child(self.0.clone())
    }
}

fn author_line(
    author_id: &str,
    label: String,
    created_at_ms: i64,
    edited_at_ms: Option<i64>,
    color: Option<u32>,
) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgba(match color {
                    Some(c) => (c << 8) | 0xff,
                    None => author_color(author_id),
                }))
                .child(label),
        )
        .child(
            div()
                .id(format!("timestamp-{author_id}-{created_at_ms}"))
                .text_xs()
                .text_color(rgba(crate::theme::TEXT_MUTED))
                .tooltip({
                    let full = format_datetime_ms(created_at_ms);
                    move |_window, cx| {
                        let full = full.clone();
                        cx.new(move |_| TooltipText(full)).into()
                    }
                })
                .child(format!(
                    "{}{}",
                    discord_timestamp_label(created_at_ms, now_ms()),
                    edited_suffix(edited_at_ms)
                )),
        )
}

pub(crate) const MAX_ATTACHMENT_BYTES: usize = 100 * 1024 * 1024;

/// First dropped file path as display text, for the attach field.
fn dropped_attachment_path(paths: &[std::path::PathBuf]) -> Option<String> {
    paths
        .first()
        .map(|path| path.to_string_lossy().into_owned())
}

fn attachment_too_large(size_bytes: usize) -> bool {
    size_bytes > MAX_ATTACHMENT_BYTES
}

pub(crate) fn guess_content_type(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".txt") || lower.ends_with(".md") {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}

fn group_reactions(
    reactions: &[discord_core::reactions::ReactionSummary],
    current_user_id: &str,
) -> Vec<(String, usize, bool)> {
    let mut groups: Vec<(String, usize, bool)> = Vec::new();
    for reaction in reactions {
        match groups
            .iter_mut()
            .find(|(emoji, _, _)| emoji == &reaction.emoji)
        {
            Some((_, count, mine)) => {
                *count += 1;
                if reaction.user_id == current_user_id {
                    *mine = true;
                }
            }
            None => groups.push((
                reaction.emoji.clone(),
                1,
                reaction.user_id == current_user_id,
            )),
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    groups
}

fn app_icon(name: &'static str, size: f32) -> gpui::AnyElement {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CACHE: OnceLock<HashMap<&'static str, std::sync::Arc<gpui::RenderImage>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mut icons = HashMap::new();
        for (name, bytes) in [
            ("pin", include_bytes!("../assets/icons/pin.png") as &[u8]),
            (
                "users",
                include_bytes!("../assets/icons/users.png") as &[u8],
            ),
            (
                "message-plus",
                include_bytes!("../assets/icons/message-plus.png") as &[u8],
            ),
            (
                "search",
                include_bytes!("../assets/icons/search.png") as &[u8],
            ),
            (
                "phone",
                include_bytes!("../assets/icons/phone.png") as &[u8],
            ),
            (
                "reply",
                include_bytes!("../assets/icons/reply.png") as &[u8],
            ),
            (
                "bookmark",
                include_bytes!("../assets/icons/bookmark.png") as &[u8],
            ),
            ("copy", include_bytes!("../assets/icons/copy.png") as &[u8]),
            (
                "forward",
                include_bytes!("../assets/icons/forward.png") as &[u8],
            ),
            (
                "pencil",
                include_bytes!("../assets/icons/pencil.png") as &[u8],
            ),
            (
                "trash",
                include_bytes!("../assets/icons/trash.png") as &[u8],
            ),
            (
                "smile",
                include_bytes!("../assets/icons/smile.png") as &[u8],
            ),
            (
                "sliders",
                include_bytes!("../assets/icons/sliders.png") as &[u8],
            ),
            ("lock", include_bytes!("../assets/icons/lock.png") as &[u8]),
            ("hash", include_bytes!("../assets/icons/hash.png") as &[u8]),
            (
                "volume",
                include_bytes!("../assets/icons/volume.png") as &[u8],
            ),
            ("mic", include_bytes!("../assets/icons/mic.png") as &[u8]),
            ("bell", include_bytes!("../assets/icons/bell.png") as &[u8]),
            ("gear", include_bytes!("../assets/icons/gear.png") as &[u8]),
            (
                "check",
                include_bytes!("../assets/icons/check.png") as &[u8],
            ),
            (
                "user-plus",
                include_bytes!("../assets/icons/user-plus.png") as &[u8],
            ),
            ("gift", include_bytes!("../assets/icons/gift.png") as &[u8]),
            (
                "sticker",
                include_bytes!("../assets/icons/sticker.png") as &[u8],
            ),
            (
                "inbox",
                include_bytes!("../assets/icons/inbox.png") as &[u8],
            ),
            ("help", include_bytes!("../assets/icons/help.png") as &[u8]),
            ("x", include_bytes!("../assets/icons/x.png") as &[u8]),
            ("gem", include_bytes!("../assets/icons/gem.png") as &[u8]),
            (
                "shopping-bag",
                include_bytes!("../assets/icons/shopping-bag.png") as &[u8],
            ),
            (
                "messages-square",
                include_bytes!("../assets/icons/messages-square.png") as &[u8],
            ),
            ("grid", include_bytes!("../assets/icons/grid.png") as &[u8]),
        ] {
            if let Ok(image) = decode_image(bytes) {
                icons.insert(name, image);
            }
        }
        icons
    });
    match cache.get(name) {
        Some(image) => gpui::img(gpui::ImageSource::Render(image.clone()))
            .w(gpui::px(size))
            .h(gpui::px(size))
            .into_any_element(),
        None => div().into_any_element(),
    }
}

fn decode_image(bytes: &[u8]) -> Result<std::sync::Arc<gpui::RenderImage>, String> {
    let decoded =
        image::load_from_memory(bytes).map_err(|error| format!("invalid image: {error}"))?;
    let frame = image::Frame::new(decoded.to_rgba8());
    Ok(std::sync::Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(frame, 1),
    )))
}

/// Total unread across one context kind ("direct", "group", ...)
/// from the "kind:id" -> count map (for rail badges).
fn unread_badge_suffix(count: i64) -> String {
    if count > 0 {
        format!(" ({count})")
    } else {
        String::new()
    }
}

fn video_frames_changed(
    previous: &std::collections::HashMap<String, usize>,
    current: &std::collections::HashMap<String, usize>,
) -> bool {
    previous != current
}

fn video_frame_pointers(
    frames: &[(String, std::sync::Arc<gpui::RenderImage>)],
) -> std::collections::HashMap<String, usize> {
    frames
        .iter()
        .map(|(identity, image)| (identity.clone(), std::sync::Arc::as_ptr(image) as usize))
        .collect()
}

fn unread_total_for_kind(counts: &std::collections::HashMap<String, i64>, kind: &str) -> i64 {
    let prefix = format!("{kind}:");
    counts
        .iter()
        .filter(|(key, _)| key.starts_with(&prefix))
        .map(|(_, value)| *value)
        .sum()
}

/// Per-server unread totals from channel counters (for rail badges).
fn server_unread_totals(
    counters: &[discord_core::read_positions::UnreadCountSummary],
) -> std::collections::HashMap<String, i64> {
    let mut totals: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for counter in counters {
        if let Some(server_id) = &counter.server_id {
            *totals.entry(server_id.clone()).or_insert(0) += counter.unread_count;
        }
    }
    totals
}

/// Owners first, then admins, then members; alphabetical within a role.
fn sort_members_by_role(members: &mut Vec<MemberSummary>) {
    fn rank(role: &str) -> u8 {
        match role {
            "owner" => 0,
            "admin" => 1,
            _ => 2,
        }
    }
    members.sort_by(|a, b| {
        rank(&a.role).cmp(&rank(&b.role)).then_with(|| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        })
    });
}

/// Appends a page of older messages (storage is newest-first) skipping
/// ids already present; returns how many were added.
fn append_older_page<T>(existing: &mut Vec<T>, page: Vec<T>, id_of: impl Fn(&T) -> &str) -> usize {
    let known: std::collections::HashSet<String> = existing
        .iter()
        .map(|item| id_of(item).to_string())
        .collect();
    let before = existing.len();
    existing.extend(page.into_iter().filter(|item| !known.contains(id_of(item))));
    existing.len() - before
}

/// Render index (oldest-first) of a message in a newest-first storage
/// list, for jump-to-message scrolling.
fn reply_jump_index(storage_ids: &[String], target_id: &str) -> Option<usize> {
    storage_ids
        .iter()
        .position(|id| id == target_id)
        .map(|position| storage_ids.len() - 1 - position)
}

/// Render index of the first (oldest) message newer than the read
/// boundary, in a newest-first storage list.
fn first_unread_render_index(created_desc: &[i64], last_read_ms: i64) -> Option<usize> {
    created_desc
        .iter()
        .enumerate()
        .rev()
        .find(|(_, created_ms)| **created_ms > last_read_ms)
        .map(|(position, _)| created_desc.len() - 1 - position)
}

fn encrypted_poll_create_payload(
    question: &str,
    options: &[String],
    expires_at_ms: Option<i64>,
) -> Option<String> {
    let question = question.trim();
    if question.is_empty() || question.chars().count() > 200 {
        return None;
    }
    if options.len() < 2 || options.len() > 4 {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let mut labels = Vec::new();
    for option in options {
        let label = option.trim();
        if label.is_empty() || label.chars().count() > 80 || !seen.insert(label.to_lowercase()) {
            return None;
        }
        labels.push(label.to_string());
    }
    let mut payload = serde_json::json!({
        "discord_poll": "create",
        "question": question,
        "options": labels,
    });
    if let Some(expires) = expires_at_ms {
        payload["expires_at_ms"] = serde_json::json!(expires);
    }
    Some(payload.to_string())
}

fn encrypted_poll_vote_payload(poll_message_id: &str, option_index: usize) -> String {
    serde_json::json!({
        "discord_poll": "vote",
        "poll": poll_message_id,
        "option": option_index,
    })
    .to_string()
}

fn parse_encrypted_poll_create(text: &str) -> Option<(String, Vec<String>, Option<i64>)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    if value.get("discord_poll")?.as_str()? != "create" {
        return None;
    }
    let question = value.get("question")?.as_str()?.trim().to_string();
    if question.is_empty() || question.chars().count() > 200 {
        return None;
    }
    let raw_options = value.get("options")?.as_array()?;
    if raw_options.len() < 2 || raw_options.len() > 4 {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let mut labels = Vec::new();
    for raw in raw_options {
        let label = raw.as_str()?.trim();
        if label.is_empty() || label.chars().count() > 80 || !seen.insert(label.to_lowercase()) {
            return None;
        }
        labels.push(label.to_string());
    }
    let expires_at_ms = value
        .get("expires_at_ms")
        .and_then(|v| v.as_i64())
        .filter(|expires| *expires > 0);
    Some((question, labels, expires_at_ms))
}

fn parse_encrypted_poll_vote(text: &str) -> Option<(String, usize)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    if value.get("discord_poll")?.as_str()? != "vote" {
        return None;
    }
    let poll = value.get("poll")?.as_str()?.trim().to_string();
    if poll.is_empty() {
        return None;
    }
    let option = usize::try_from(value.get("option")?.as_u64()?).ok()?;
    Some((poll, option))
}

fn poll_has_ended(expires_at_ms: Option<i64>, now_ms: i64) -> bool {
    expires_at_ms.is_some_and(|expires| now_ms >= expires)
}

fn build_encrypted_polls(
    messages: &[discord_core::servers::EncryptedChannelMessageSummary],
    plaintext: &std::collections::HashMap<String, String>,
    current_user_id: &str,
) -> std::collections::HashMap<String, PollSummary> {
    let mut ordered: Vec<&discord_core::servers::EncryptedChannelMessageSummary> =
        messages.iter().collect();
    ordered.sort_by_key(|message| message.created_at_ms);

    let mut creates: std::collections::HashMap<
        String,
        (String, Vec<String>, String, String, i64, Option<i64>),
    > = std::collections::HashMap::new();
    for message in &ordered {
        let Some(text) = plaintext.get(&message.id) else {
            continue;
        };
        if let Some((question, options, expires_at_ms)) = parse_encrypted_poll_create(text) {
            creates.insert(
                message.id.clone(),
                (
                    question,
                    options,
                    message.sender_user_id.clone(),
                    message.channel_id.clone(),
                    message.created_at_ms,
                    expires_at_ms,
                ),
            );
        }
    }

    let mut votes: std::collections::HashMap<String, std::collections::HashMap<String, usize>> =
        std::collections::HashMap::new();
    for message in &ordered {
        let Some(text) = plaintext.get(&message.id) else {
            continue;
        };
        let Some((poll_id, option_index)) = parse_encrypted_poll_vote(text) else {
            continue;
        };
        let Some((_, options, _, _, created_at_ms, expires_at_ms)) = creates.get(&poll_id) else {
            continue;
        };
        if message.created_at_ms < *created_at_ms || option_index >= options.len() {
            continue;
        }
        if expires_at_ms.is_some_and(|expires| message.created_at_ms >= expires) {
            continue;
        }
        votes
            .entry(poll_id)
            .or_default()
            .insert(message.sender_user_id.clone(), option_index);
    }

    let mut polls = std::collections::HashMap::new();
    for (message_id, (question, labels, created_by, channel_id, _, expires_at_ms)) in creates {
        let poll_votes = votes.get(&message_id);
        let mut options: Vec<PollOptionSummary> = labels
            .iter()
            .enumerate()
            .map(|(index, label)| PollOptionSummary {
                id: index.to_string(),
                label: label.clone(),
                votes: poll_votes
                    .map(|by_sender| {
                        by_sender
                            .values()
                            .filter(|choice| **choice == index)
                            .count() as i64
                    })
                    .unwrap_or(0),
            })
            .collect();
        let total_votes: i64 = options.iter().map(|option| option.votes).sum();
        let user_vote_option_id = poll_votes
            .and_then(|by_sender| by_sender.get(current_user_id))
            .map(|index| index.to_string());
        polls.insert(
            message_id.clone(),
            PollSummary {
                id: message_id.clone(),
                channel_id,
                message_id,
                question,
                created_by,
                options: std::mem::take(&mut options),
                total_votes,
                user_vote_option_id,
                expires_at_ms,
            },
        );
    }
    polls
}

fn switch_draft(
    drafts: &mut std::collections::HashMap<String, String>,
    old_key: Option<&str>,
    current_text: &str,
    new_key: Option<&str>,
) -> String {
    if let Some(key) = old_key {
        if current_text.is_empty() {
            drafts.remove(key);
        } else {
            drafts.insert(key.to_string(), current_text.to_string());
        }
    }
    new_key
        .and_then(|key| drafts.get(key))
        .cloned()
        .unwrap_or_default()
}

fn day_number(ms: i64) -> i64 {
    ms.div_euclid(86_400_000)
}

fn day_header_label(ms: i64, today_ms: i64) -> String {
    let day = day_number(ms);
    let today = day_number(today_ms);
    if day == today {
        "Today".to_string()
    } else if day == today - 1 {
        "Yesterday".to_string()
    } else {
        format_datetime_ms(ms)
            .split(' ')
            .next()
            .unwrap_or_default()
            .to_string()
    }
}

fn day_header(created_at_ms: i64, today_ms: i64) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_4()
        .pt_3()
        .child(
            div()
                .flex_1()
                .h(gpui::px(1.0))
                .bg(rgba(crate::theme::BORDER)),
        )
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgba(crate::theme::TEXT_SECONDARY))
                .child(day_header_label(created_at_ms, today_ms).to_uppercase()),
        )
        .child(
            div()
                .flex_1()
                .h(gpui::px(1.0))
                .bg(rgba(crate::theme::BORDER)),
        )
}

fn unread_divider() -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_4()
        .py_1()
        .child(
            div()
                .flex_1()
                .h(gpui::px(1.0))
                .bg(rgba(crate::theme::DANGER)),
        )
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgba(crate::theme::DANGER))
                .child("New"),
        )
        .child(
            div()
                .flex_1()
                .h(gpui::px(1.0))
                .bg(rgba(crate::theme::DANGER)),
        )
}

/// Render index of the newest message (lists render oldest first).
fn newest_scroll_target(item_count: usize) -> Option<usize> {
    item_count.checked_sub(1)
}

fn oldest_created_ms<T>(items: &[T], created_of: impl Fn(&T) -> i64) -> Option<i64> {
    items.iter().map(|item| created_of(item)).min()
}

/// Decrypts one page of MLS summaries into id -> plaintext.
fn decrypt_page(
    provider: &crate::mls_keys::MlsProvider,
    group_id: &str,
    pairs: &[(&str, &str)],
) -> std::collections::HashMap<String, String> {
    let mut plaintext = std::collections::HashMap::new();
    for (id, ciphertext_b64) in pairs {
        let text = STANDARD
            .decode(ciphertext_b64)
            .ok()
            .and_then(|bytes| crate::mls_session::decrypt_direct(provider, group_id, &bytes).ok())
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_else(|| "[undecryptable message]".to_string());
        plaintext.insert((*id).to_string(), text);
    }
    plaintext
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaToggleAction {
    Mute,
    Unmute,
    NextJoin,
}

/// Decides what a camera toggle does: real-time when a camera track was
/// published at join, otherwise the change waits for the next join.
fn should_auto_rejoin_voice(
    joined_channel_id: Option<&str>,
    selected_channel_id: Option<&str>,
    connected: bool,
) -> bool {
    !connected && joined_channel_id.is_some() && joined_channel_id == selected_channel_id
}

fn screen_share_next_join_status(capture_included: bool) -> &'static str {
    if capture_included {
        "Screen share applies on next join"
    } else {
        "Screen sharing is not included in this build"
    }
}

fn member_to_user_summary(member: &MemberSummary) -> UserSummary {
    UserSummary {
        id: member.user_id.clone(),
        email: String::new(),
        username: member.username.clone(),
        display_name: member.display_name.clone(),
        avatar_file_id: member.avatar_file_id.clone(),
    }
}

fn media_toggle_action(published: bool, turning_on: bool) -> MediaToggleAction {
    match (published, turning_on) {
        (false, true) => MediaToggleAction::NextJoin,
        (_, true) => MediaToggleAction::Unmute,
        (_, false) => MediaToggleAction::Mute,
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether the access token should be refreshed now. Unknown expiry
/// (legacy stored sessions) counts as due so it is renewed once.
pub(crate) fn token_refresh_due(expires_at_ms: Option<i64>, now_ms: i64) -> bool {
    expires_at_ms.is_none_or(|expires| now_ms >= expires)
}

/// Refresh instant: 60 s before the server-side expiry. A zero lifetime
/// is due immediately.
pub(crate) fn token_expiry_ms(now_ms: i64, expires_in_s: u64) -> i64 {
    if expires_in_s == 0 {
        return now_ms;
    }
    now_ms + (expires_in_s.saturating_sub(60) * 1000) as i64
}

/// Whether scrolling to the top should auto-load an older page: only
/// once per arrival at the top (armed), only with a full page loaded
/// and more history believed available.
fn auto_load_fires(top_index: usize, armed: bool, exhausted: bool, len: usize) -> bool {
    top_index == 0 && armed && !exhausted && len >= 50
}

/// User ids whose typing state is still fresh, sorted for determinism.
fn active_typing_ids(typing: &std::collections::HashMap<String, i64>, now_ms: i64) -> Vec<String> {
    let mut ids: Vec<String> = typing
        .iter()
        .filter(|(_, expires)| **expires > now_ms)
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids
}

fn format_typing_summary(names: &[String]) -> Option<String> {
    match names.len() {
        0 => None,
        1 => Some(format!("{} is typing\u{2026}", names[0])),
        2 => Some(format!("{} and {} are typing\u{2026}", names[0], names[1])),
        3 => Some(format!(
            "{}, {} and {} are typing\u{2026}",
            names[0], names[1], names[2]
        )),
        n => Some(format!(
            "{}, {} and {} others are typing\u{2026}",
            names[0],
            names[1],
            n - 2
        )),
    }
}

/// Original file name for a download, from the last segment of the
/// presigned object URL; falls back to the file id.
fn attachment_download_name(download_url: &str, file_id: &str) -> String {
    let path = download_url.split('?').next().unwrap_or(download_url);
    // Object keys use '/' separators; also tolerate backslashes.
    let last = path.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let sanitized: String = last
        .chars()
        .map(|ch| {
            if ch == '/' || ch == '\\' || ch.is_control() {
                '_'
            } else {
                ch
            }
        })
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        file_id.to_string()
    } else {
        sanitized
    }
}

/// First non-existing path for `name` inside `dir` ("name (1).ext", ...).
fn unique_download_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = std::path::Path::new(name);
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string());
    let extension = path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()))
        .unwrap_or_default();
    for n in 1.. {
        let candidate = dir.join(format!("{stem} ({n}){extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!()
}

fn downloads_dir() -> std::path::PathBuf {
    match std::env::var_os("HOME") {
        Some(home) => std::path::PathBuf::from(home).join("Downloads"),
        None => std::env::temp_dir(),
    }
}

/// Default thread title from a message body: its first line, trimmed
/// and capped at the server's 100-character limit.
fn thread_title_from_body(body: &str) -> String {
    let first_line = body.lines().next().unwrap_or("").trim();
    if first_line.is_empty() {
        return "Thread".to_string();
    }
    first_line.chars().take(100).collect()
}

/// Whether a video tile (keyed by LiveKit identity, "local" for our own
/// camera) belongs to a currently-speaking participant.
/// Whether the screen track can still be toggled live: published at
/// join and its capture task has not been stopped by an earlier mute.
fn tile_is_speaking(
    speaking: &std::collections::HashSet<String>,
    tile_identity: &str,
    current_user_id: &str,
) -> bool {
    let identity = if tile_identity == "local" {
        current_user_id
    } else {
        tile_identity
    };
    speaking.contains(identity)
}

fn is_double_click_count(click_count: usize) -> bool {
    click_count >= 2
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ForwardTargetKind {
    Direct,
    Group,
    Channel,
}

#[derive(Debug, Clone, PartialEq)]
struct ForwardingMessage {
    body: String,
    attachment_ids: Vec<String>,
    source_group_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct ForwardTarget {
    kind: ForwardTargetKind,
    id: String,
    label: String,
    server_id: Option<String>,
    encrypted: bool,
}

fn forward_targets(
    directs: &[DirectConversationListItem],
    groups: &[GroupSummary],
    channel_entries: &[(String, String, bool, Vec<ChannelSummary>)],
) -> Vec<ForwardTarget> {
    let mut targets: Vec<ForwardTarget> = directs
        .iter()
        .map(|item| ForwardTarget {
            kind: ForwardTargetKind::Direct,
            id: item.conversation_id.clone(),
            label: item.peer_display_name.clone(),
            server_id: None,
            encrypted: false,
        })
        .collect();
    targets.extend(groups.iter().map(|group| ForwardTarget {
        kind: ForwardTargetKind::Group,
        id: group.id.clone(),
        label: group.name.clone(),
        server_id: None,
        encrypted: false,
    }));
    for (server_id, server_name, encrypted, channels) in channel_entries {
        targets.extend(
            channels
                .iter()
                .filter(|channel| channel.kind == "text")
                .map(|channel| ForwardTarget {
                    kind: ForwardTargetKind::Channel,
                    id: channel.id.clone(),
                    label: format!("{server_name} #{}", channel.name),
                    server_id: Some(server_id.clone()),
                    encrypted: *encrypted,
                }),
        );
    }
    targets
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuickTargetKind {
    Channel,
    Direct,
    Group,
    Server,
}

#[derive(Debug, Clone, PartialEq)]
struct QuickTarget {
    kind: QuickTargetKind,
    id: String,
    label: String,
    server_id: Option<String>,
}

fn quick_move_selection(current: usize, delta: i32, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let next = current as i32 + delta;
    next.clamp(0, len as i32 - 1) as usize
}

fn is_shortcuts_help_key(key: &str, control: bool, platform: bool) -> bool {
    !control && !platform && key == "?"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnterAction {
    Send,
    SaveEdit,
    None,
}

/// Routes an Enter keypress by focus: editing wins over composing;
/// Shift+Enter is left to the text input (newline insertion).
fn enter_action(shift: bool, composer_focused: bool, edit_focused: bool) -> EnterAction {
    if shift {
        return EnterAction::None;
    }
    if edit_focused {
        EnterAction::SaveEdit
    } else if composer_focused {
        EnterAction::Send
    } else {
        EnterAction::None
    }
}

fn is_quick_switch_keystroke(key: &str, control: bool, platform: bool) -> bool {
    (control || platform) && key.eq_ignore_ascii_case("k")
}

/// Jump-to targets for the quick switcher: channels of the selected
/// server, direct conversations and groups, filtered by the query.
fn quick_targets(
    query: &str,
    channels: &[ChannelSummary],
    directs: &[DirectConversationListItem],
    groups: &[GroupSummary],
    servers: &[discord_core::servers::ServerSummary],
    server_id: &str,
) -> Vec<QuickTarget> {
    let needle = query.trim().to_lowercase();
    let mut targets: Vec<QuickTarget> = channels
        .iter()
        .map(|channel| QuickTarget {
            kind: QuickTargetKind::Channel,
            id: channel.id.clone(),
            label: format!("#{}", channel.name),
            server_id: Some(server_id.to_string()),
        })
        .collect();
    targets.extend(directs.iter().map(|item| QuickTarget {
        kind: QuickTargetKind::Direct,
        id: item.conversation_id.clone(),
        label: item.peer_display_name.clone(),
        server_id: None,
    }));
    targets.extend(groups.iter().map(|group| QuickTarget {
        kind: QuickTargetKind::Group,
        id: group.id.clone(),
        label: group.name.clone(),
        server_id: None,
    }));
    targets.extend(servers.iter().map(|server| QuickTarget {
        kind: QuickTargetKind::Server,
        id: server.id.clone(),
        label: server.name.clone(),
        server_id: Some(server.id.clone()),
    }));
    targets.retain(|target| needle.is_empty() || target.label.to_lowercase().contains(&needle));
    targets.truncate(12);
    targets
}

fn channel_in_collapsed_category(
    category_id: Option<&str>,
    collapsed: &std::collections::HashSet<String>,
) -> bool {
    category_id.is_some_and(|id| collapsed.contains(id))
}

fn window_title_text(
    mode: HomeMode,
    channel_label: Option<&str>,
    server_name: Option<&str>,
    peer_or_group_name: Option<&str>,
    unread_total: i64,
) -> String {
    let base = match mode {
        HomeMode::Servers => match (channel_label, server_name) {
            (Some(channel), Some(server)) => format!("{channel} \u{2014} {server}"),
            (Some(channel), None) => channel.to_string(),
            (None, Some(server)) => server.to_string(),
            (None, None) => "Discord".to_string(),
        },
        HomeMode::Direct | HomeMode::Groups => peer_or_group_name
            .map(|name| name.to_string())
            .unwrap_or_else(|| "Discord".to_string()),
    };
    if unread_total > 0 {
        format!("({unread_total}) {base}")
    } else {
        base
    }
}

fn category_move_label(category_name: Option<&str>) -> String {
    match category_name {
        Some(name) => format!("Move to {name}"),
        None => "Move to no category".to_string(),
    }
}

fn voice_count_suffix(count: i64) -> String {
    if count > 0 {
        count.to_string()
    } else {
        String::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InlineKind {
    Plain,
    Bold,
    Italic,
    Underline,
    Code,
    Link,
    Mention,
    Spoiler,
}

fn push_plain_span(spans: &mut Vec<(InlineKind, String)>, plain: &mut String) {
    if !plain.is_empty() {
        spans.push((InlineKind::Plain, std::mem::take(plain)));
    }
}

/// Minimal inline markup: **bold**, *italic*, `code`, bare URLs as
/// links. No nesting; unmatched markers stay literal.
fn parse_inline_markup(text: &str) -> Vec<(InlineKind, String)> {
    let mut spans: Vec<(InlineKind, String)> = Vec::new();
    let mut plain = String::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let at_boundary = i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\n';
        if at_boundary && rest.starts_with('@') {
            let word_len = rest[1..]
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '.' | '-'))
                .map(|ch| ch.len_utf8())
                .sum::<usize>();
            if word_len > 0 {
                push_plain_span(&mut spans, &mut plain);
                spans.push((InlineKind::Mention, rest[..1 + word_len].to_string()));
                i += 1 + word_len;
                continue;
            }
        }
        if rest.starts_with("__") {
            if let Some(close) = rest[2..].find("__") {
                let inner = &rest[2..2 + close];
                if !inner.is_empty() {
                    push_plain_span(&mut spans, &mut plain);
                    spans.push((InlineKind::Underline, inner.to_string()));
                    i += 2 + close + 2;
                    continue;
                }
            }
        }
        if rest.starts_with("||") {
            if let Some(close) = rest[2..].find("||") {
                let inner = &rest[2..2 + close];
                if !inner.is_empty() {
                    push_plain_span(&mut spans, &mut plain);
                    spans.push((InlineKind::Spoiler, inner.to_string()));
                    i += 2 + close + 2;
                    continue;
                }
            }
        }
        if at_boundary && (rest.starts_with("http://") || rest.starts_with("https://")) {
            let end = rest
                .find(|ch: char| ch.is_whitespace())
                .unwrap_or(rest.len());
            let mut link = &rest[..end];
            while let Some(last) = link.chars().last() {
                if matches!(last, '.' | ',' | '!' | '?' | ';' | ':') {
                    link = &link[..link.len() - last.len_utf8()];
                } else {
                    break;
                }
            }
            let trailing = &rest[link.len()..end];
            push_plain_span(&mut spans, &mut plain);
            spans.push((InlineKind::Link, link.to_string()));
            plain.push_str(trailing);
            i += end;
            continue;
        }
        if rest.starts_with("**") {
            if let Some(close) = rest[2..].find("**") {
                let inner = &rest[2..2 + close];
                if !inner.is_empty() {
                    push_plain_span(&mut spans, &mut plain);
                    spans.push((InlineKind::Bold, inner.to_string()));
                    i += 2 + close + 2;
                    continue;
                }
            }
        }
        if rest.starts_with('*') && !rest.starts_with("**") {
            if let Some(close) = rest[1..].find('*') {
                let inner = &rest[1..1 + close];
                if !inner.is_empty() {
                    push_plain_span(&mut spans, &mut plain);
                    spans.push((InlineKind::Italic, inner.to_string()));
                    i += 1 + close + 1;
                    continue;
                }
            }
        }
        if let Some(stripped) = rest.strip_prefix('`') {
            if let Some(close) = stripped.find('`') {
                let inner = &stripped[..close];
                if !inner.is_empty() {
                    push_plain_span(&mut spans, &mut plain);
                    spans.push((InlineKind::Code, inner.to_string()));
                    i += 1 + close + 1;
                    continue;
                }
            }
        }
        let ch_len = rest.chars().next().map(|ch| ch.len_utf8()).unwrap_or(1);
        plain.push_str(&rest[..ch_len]);
        i += ch_len;
    }
    push_plain_span(&mut spans, &mut plain);
    spans
}

fn edited_suffix(edited_at_ms: Option<i64>) -> &'static str {
    if edited_at_ms.is_some() {
        " (edited)"
    } else {
        ""
    }
}

fn typing_due(last_sent_ms: Option<i64>, now_ms: i64) -> bool {
    last_sent_ms.is_none_or(|last| now_ms - last >= 3_000)
}

/// Full UTC date/time ("2023-11-14 22:13") for tooltips; the civil
/// conversion uses Howard Hinnant's days-from-civil inverse.
fn format_datetime_ms(created_at_ms: i64) -> String {
    let total_seconds = created_at_ms.div_euclid(1000);
    let days = total_seconds.div_euclid(86_400);
    let secs_of_day = total_seconds.rem_euclid(86_400);
    let hours = secs_of_day / 3600;
    let minutes = (secs_of_day % 3600) / 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02} {hours:02}:{minutes:02}")
}

fn format_time_ms(created_at_ms: i64) -> String {
    let total_seconds = created_at_ms.div_euclid(1000);
    let hours = (total_seconds / 3600).rem_euclid(24);
    let minutes = (total_seconds / 60).rem_euclid(60);
    format!("{hours:02}:{minutes:02}")
}

fn discord_timestamp_label(created_at_ms: i64, now_ms: i64) -> String {
    let day_ms = 86_400_000;
    let created_day = created_at_ms.div_euclid(day_ms);
    let now_day = now_ms.div_euclid(day_ms);
    let secs = created_at_ms.div_euclid(1000).rem_euclid(86_400);
    let hours = secs / 3600;
    let minutes = (secs / 60) % 60;
    let hour12 = match hours % 12 {
        0 => 12,
        h => h,
    };
    let suffix = if hours < 12 { "AM" } else { "PM" };
    let time = format!("{hour12}:{minutes:02} {suffix}");
    if created_day == now_day {
        format!("Today at {time}")
    } else if created_day == now_day - 1 {
        format!("Yesterday at {time}")
    } else {
        let z = created_day + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if month <= 2 { y + 1 } else { y };
        format!("{month:02}/{day:02}/{year:04}")
    }
}

fn labelled_field(label: &'static str, input: Entity<TextInput>) -> impl IntoElement {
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

impl Render for HomeScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_fresh_token();
        let desired_placeholder = match self.mode {
            HomeMode::Servers => self
                .selected_channel_id
                .as_ref()
                .and_then(|id| self.channels.iter().find(|channel| &channel.id == id))
                .filter(|channel| channel.kind != "voice")
                .map(|channel| format!("Message #{}", channel.name))
                .unwrap_or_else(|| "Message".to_string()),
            HomeMode::Direct => self
                .selected_peer
                .as_ref()
                .map(|peer| format!("Message @{}", peer.display_name))
                .unwrap_or_else(|| "Message".to_string()),
            HomeMode::Groups => "Encrypted group message".to_string(),
        };
        let composer = match self.mode {
            HomeMode::Servers => &self.composer_input,
            HomeMode::Direct => &self.dm_composer,
            HomeMode::Groups => &self.group_composer,
        };
        if composer.read_with(cx, |input, _| input.placeholder().to_string()) != desired_placeholder
        {
            composer.update(cx, |input, _| input.set_placeholder(&desired_placeholder));
        }
        if self.realtime_key.is_none() {
            self.start_realtime_listener(cx);
        }
        self.maybe_auto_load_older();
        let selected_server_name = self
            .selected_server_id
            .as_ref()
            .and_then(|id| self.servers.iter().find(|server| &server.id == id))
            .map(|server| server.name.clone());
        let selected_server_name_for_title = selected_server_name.clone();

        let mut channel_list = div().flex().flex_col().gap_1();
        let mut grouped_channels: Vec<(&ChannelSummary, Option<String>)> = Vec::new();
        for category in &self.categories {
            let category_id = category.id.clone();
            let new_channel_category_id = category.id.clone();
            let hover_category_id = category.id.clone();
            let is_collapsed = self.collapsed_categories.contains(&category.id);
            channel_list = channel_list.child(
                div()
                    .id(format!("category-{}", category.id))
                    .px_3()
                    .pt_2()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgba(0xa6adc8ff))
                    .cursor_pointer()
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        if screen.collapsed_categories.contains(&category_id) {
                            screen.collapsed_categories.remove(&category_id);
                        } else {
                            screen.collapsed_categories.insert(category_id.clone());
                        }
                        cx.notify();
                    }))
                    .on_hover(cx.listener(move |screen, hovered, _, cx| {
                        if *hovered {
                            screen.hovered_category = Some(hover_category_id.clone());
                        } else if screen.hovered_category.as_deref()
                            == Some(hover_category_id.as_str())
                        {
                            screen.hovered_category = None;
                        }
                        cx.notify();
                    }))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(format!(
                        "{} {}",
                        if is_collapsed { "\u{25b8}" } else { "\u{25be}" },
                        category.name.to_uppercase()
                    )))
                    .child(
                        if self.hovered_category.as_deref() == Some(category.id.as_str()) {
                            div()
                                .id(format!("new-channel-in-category-{}", category.id))
                                .px_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    cx.stop_propagation();
                                    screen.show_new_channel = true;
                                    screen.show_new_category = false;
                                    screen.show_new_thread = false;
                                    screen.show_new_server = false;
                                    screen.show_join = false;
                                    screen.new_channel_category_id =
                                        Some(new_channel_category_id.clone());
                                    cx.notify();
                                }))
                                .child("+")
                                .into_any_element()
                        } else {
                            div().into_any_element()
                        },
                    ),
            );
            if is_collapsed {
                continue;
            }
            for channel in self
                .channels
                .iter()
                .filter(|channel| channel.category_id.as_deref() == Some(category.id.as_str()))
            {
                grouped_channels.push((channel, Some(category.id.clone())));
            }
        }
        for channel in self
            .channels
            .iter()
            .filter(|channel| channel.category_id.is_none())
        {
            grouped_channels.push((channel, None));
        }
        for (channel, _category_id) in grouped_channels {
            let channel_id = channel.id.clone();
            let hover_channel_id = channel_id.clone();
            let selected = self.selected_channel_id.as_deref() == Some(channel.id.as_str());
            let channel_unread = self.unread_for("channel", &channel.id);
            channel_list = channel_list.child(
                div()
                    .id(channel.id.clone())
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .relative()
                    .cursor_pointer()
                    .font_weight(if channel_unread > 0 {
                        gpui::FontWeight::BOLD
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .bg(if selected {
                        rgba(0x404249ff)
                    } else if self.hovered_channel.as_deref() == Some(channel.id.as_str()) {
                        rgba(0xffffff0a)
                    } else {
                        rgba(0x00000000)
                    })
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.select_channel(channel_id.clone(), cx)
                    }))
                    .on_hover(cx.listener(move |screen, hovered, _, cx| {
                        if *hovered {
                            screen.hovered_channel = Some(hover_channel_id.clone());
                        } else if screen.hovered_channel.as_deref()
                            == Some(hover_channel_id.as_str())
                        {
                            screen.hovered_channel = None;
                        }
                        cx.notify();
                    }))
                    .child({
                        let unread = self.unread_for("channel", &channel.id);
                        let voice_count = self.voice_counts.get(&channel.id).copied().unwrap_or(0);
                        let slow_suffix = if channel.slowmode_seconds > 0 {
                            format!(" \u{23f1}{}s", channel.slowmode_seconds)
                        } else {
                            String::new()
                        };
                        let lock_suffix = if channel.locked { " (locked)" } else { "" };
                        let label = if unread > 0 {
                            format!("{}{slow_suffix}{lock_suffix} ({unread})", channel.name)
                        } else {
                            format!("{}{slow_suffix}{lock_suffix}", channel.name)
                        };
                        let icon = if channel.kind == "voice" {
                            app_icon("volume", 16.0)
                        } else if channel.is_private {
                            app_icon("lock", 16.0)
                        } else {
                            app_icon("hash", 16.0)
                        };
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(icon)
                            .child(div().flex_1().child(label))
                            .child(if voice_count > 0 {
                                div()
                                    .text_sm()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .child(voice_count_suffix(voice_count))
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            })
                            .child(
                                if self.hovered_channel.as_deref() == Some(channel.id.as_str()) {
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .id(format!("invite-channel-{}", channel.id))
                                                .px_0p5()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    cx.stop_propagation();
                                                    screen.create_invite(cx);
                                                }))
                                                .child(app_icon("user-plus", 14.0)),
                                        )
                                        .child(
                                            div()
                                                .id(format!("channel-settings-{}", channel.id))
                                                .px_0p5()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    cx.stop_propagation();
                                                    screen.show_server_tools = true;
                                                    cx.notify();
                                                }))
                                                .child(app_icon("gear", 14.0)),
                                        )
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                },
                            )
                    })
                    .child(if channel_unread > 0 {
                        div()
                            .absolute()
                            .left(gpui::px(0.0))
                            .top(gpui::px(14.0))
                            .w(gpui::px(4.0))
                            .h(gpui::px(8.0))
                            .rounded_full()
                            .bg(rgba(0xffffffff))
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }),
            );
            if channel.kind == "voice" {
                if let Some(participants) = self.voice_participants_by_channel.get(&channel.id) {
                    for participant in participants {
                        let speaking = self.voice_speaking_snapshot.contains(&participant.user_id);
                        let small_avatar = if let Some(image) = self
                            .avatar_files
                            .get(&participant.user_id)
                            .and_then(|fid| self.avatar_images.get(fid))
                        {
                            div()
                                .w(gpui::px(20.0))
                                .h(gpui::px(20.0))
                                .rounded_full()
                                .overflow_hidden()
                                .flex_none()
                                .child(
                                    gpui::img(gpui::ImageSource::Render(image.clone()))
                                        .w(gpui::px(20.0))
                                        .h(gpui::px(20.0)),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .w(gpui::px(20.0))
                                .h(gpui::px(20.0))
                                .rounded_full()
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(rgba(author_color(&participant.user_id)))
                                .text_color(rgba(0xffffffff))
                                .child(
                                    div()
                                        .text_xs()
                                        .child(avatar_initials(&participant.display_name)),
                                )
                                .into_any_element()
                        };
                        channel_list = channel_list.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .pl_6()
                                .py_0p5()
                                .child(
                                    div()
                                        .rounded_full()
                                        .border_2()
                                        .border_color(if speaking {
                                            rgba(crate::theme::SUCCESS)
                                        } else {
                                            rgba(0x00000000)
                                        })
                                        .child(small_avatar),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(if speaking {
                                            rgba(crate::theme::TEXT)
                                        } else {
                                            rgba(crate::theme::TEXT_SECONDARY)
                                        })
                                        .child(participant.display_name.clone()),
                                ),
                        );
                    }
                }
            }
        }

        let selected_server_icon = self
            .selected_server_id
            .as_ref()
            .and_then(|id| self.servers.iter().find(|server| &server.id == id))
            .and_then(|server| server.icon_file_id.clone())
            .and_then(|file_id| self.avatar_images.get(&file_id).cloned());

        let mut channel_column = div()
            .bg(rgba(crate::theme::BG_PANEL))
            .w(gpui::px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .px_2()
            .pt_3()
            .border_r_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(if let Some(image) = &selected_server_icon {
                        div()
                            .w(gpui::px(32.0))
                            .h(gpui::px(32.0))
                            .rounded_full()
                            .overflow_hidden()
                            .flex_none()
                            .child(
                                gpui::img(gpui::ImageSource::Render(image.clone()))
                                    .w(gpui::px(32.0))
                                    .h(gpui::px(32.0)),
                            )
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(
                        div()
                            .flex_1()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(selected_server_name.unwrap_or_else(|| "Channels".to_string())),
                    )
                    .child(
                        div()
                            .id("server-menu-toggle")
                            .px_1()
                            .py_0p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.show_server_menu = !screen.show_server_menu;
                                cx.notify();
                            }))
                            .child("\u{2304}"),
                    ),
            )
            .child(channel_list);

        if self.selected_server_id.is_some() {
            for thread in &self.threads {
                let thread_id = thread.id.clone();
                channel_column = channel_column.child(
                    div()
                        .id(format!("thread-{}", thread.id))
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff11))
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.select_channel(thread_id.clone(), cx)
                        }))
                        .child({
                            let tags = self
                                .forum_topics
                                .iter()
                                .find(|entry| entry.topic.id == thread.id)
                                .map(|entry| entry.tags.join(", "))
                                .unwrap_or_default();
                            let suffix =
                                unread_badge_suffix(self.unread_for("channel", &thread.id));
                            let locked_suffix = if thread.locked { " (locked)" } else { "" };
                            let label = if tags.is_empty() {
                                format!("{}{locked_suffix}{suffix}", thread.name)
                            } else {
                                format!("{} [{tags}]{locked_suffix}{suffix}", thread.name)
                            };
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(app_icon("message-plus", 16.0))
                                .child(div().flex_1().child(label))
                        }),
                );
            }
            if self.show_server_tools {
                channel_column = channel_column
                    .child(labelled_field("Tag name", self.forum_tag_input.clone()))
                    .child(
                        div()
                            .id("create-forum-tag")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0xffffff22))
                            .on_click(cx.listener(|screen, _, _, cx| screen.create_forum_tag(cx)))
                            .child("New tag in selected forum"),
                    )
                    .child(labelled_field(
                        "Tag ID (inside a forum thread)",
                        self.forum_tag_id_input.clone(),
                    ))
                    .child(
                        div()
                            .id("assign-forum-tag")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0xffffff22))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.assign_tag_to_selected_topic(cx)
                            }))
                            .child("Add tag to this thread"),
                    );
            }
            if self.selected_channel_is_voice() {
                let joined_here = self.joined_voice_channel_id.is_some();
                channel_column = channel_column
                    .child(
                        div()
                            .id(if joined_here {
                                "leave-voice"
                            } else {
                                "join-voice"
                            })
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0x5865f2ff))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                if screen.joined_voice_channel_id.is_some() {
                                    screen.leave_voice(cx)
                                } else {
                                    screen.join_voice(cx)
                                }
                            }))
                            .child(if joined_here {
                                "Leave voice"
                            } else {
                                "Join voice"
                            }),
                    )
                    .child(
                        div()
                            .id("toggle-voice-mic")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0xffffff22))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.voice_mic_on = !screen.voice_mic_on;
                                if let Some(client) = &screen.voice_client {
                                    client.set_mic_muted(!screen.voice_mic_on);
                                    screen.status = if screen.voice_mic_on {
                                        "Microphone unmuted".to_string()
                                    } else {
                                        "Microphone muted".to_string()
                                    };
                                } else {
                                    screen.status = "Microphone applies on next join".to_string();
                                }
                                cx.notify();
                            }))
                            .child(if self.voice_mic_on {
                                "Mic: On"
                            } else {
                                "Mic: Off"
                            }),
                    )
                    .child(
                        div()
                            .id("toggle-voice-camera")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0xffffff22))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.voice_camera_on = !screen.voice_camera_on;
                                if screen.voice_client.is_none() {
                                    screen.status = "Camera applies on next join".to_string();
                                } else {
                                    match media_toggle_action(
                                        screen.voice_camera_published,
                                        screen.voice_camera_on,
                                    ) {
                                        MediaToggleAction::Mute => {
                                            if let Some(client) = &screen.voice_client {
                                                client.set_camera_muted(true);
                                            }
                                            screen.voice_camera_capture_stopped = true;
                                            screen.status = "Camera stopped".to_string();
                                        }
                                        MediaToggleAction::Unmute => {
                                            if let Some(client) = &screen.voice_client {
                                                client.set_camera_muted(false);
                                            }
                                            screen.voice_camera_capture_stopped = false;
                                            screen.status = "Camera on".to_string();
                                        }
                                        MediaToggleAction::NextJoin => {
                                            screen.status =
                                                "Camera applies on next join".to_string();
                                        }
                                    }
                                }
                                cx.notify();
                            }))
                            .child(if self.voice_camera_on {
                                "Camera: On"
                            } else {
                                "Camera: Off"
                            }),
                    )
                    .child(
                        div()
                            .id("toggle-voice-screen")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgba(0xffffff22))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.voice_screen_on = !screen.voice_screen_on;
                                if screen.voice_client.is_none() {
                                    screen.status =
                                        screen_share_next_join_status(cfg!(feature = "capture"))
                                            .to_string();
                                } else {
                                    match media_toggle_action(
                                        screen.voice_screen_published,
                                        screen.voice_screen_on,
                                    ) {
                                        MediaToggleAction::Mute => {
                                            if let Some(client) = &screen.voice_client {
                                                client.set_screen_muted(true);
                                            }
                                            screen.voice_screen_capture_stopped = true;
                                            screen.status = "Screen share stopped".to_string();
                                        }
                                        MediaToggleAction::Unmute => {
                                            if let Some(client) = &screen.voice_client {
                                                client.set_screen_muted(false);
                                            }
                                            screen.voice_screen_capture_stopped = false;
                                            screen.status = "Screen share on".to_string();
                                        }
                                        MediaToggleAction::NextJoin => {
                                            screen.status = screen_share_next_join_status(cfg!(
                                                feature = "capture"
                                            ))
                                            .to_string();
                                        }
                                    }
                                }
                                cx.notify();
                            }))
                            .child(if self.voice_screen_on {
                                "Screen: On"
                            } else {
                                "Screen: Off"
                            }),
                    )
                    .child({
                        let mut row = div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .text_sm()
                            .text_color(rgba(0xa6adc8ff))
                            .child("In voice:");
                        for (index, participant) in self.voice_participants.iter().enumerate() {
                            if index > 0 {
                                row = row.child(",");
                            }
                            let speaking =
                                self.voice_speaking_snapshot.contains(&participant.user_id);
                            row = row.child(
                                div()
                                    .font_weight(if speaking {
                                        gpui::FontWeight::BOLD
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(if speaking {
                                        rgba(crate::theme::TEXT)
                                    } else {
                                        rgba(0xa6adc8ff)
                                    })
                                    .child(participant.display_name.clone()),
                            );
                        }
                        if self.voice_participants.is_empty() {
                            row = row.child("nobody yet");
                        }
                        row
                    });
            }
        }

        let mut mode_column = div()
            .bg(rgba(crate::theme::BG_RAIL))
            .w(gpui::px(72.0))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_3()
            .border_r_1()
            .border_color(rgba(0xffffff12));

        let rail_circle = |selected: bool| {
            div()
                .w(gpui::px(48.0))
                .h(gpui::px(48.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .rounded(if selected {
                    gpui::px(16.0)
                } else {
                    gpui::px(24.0)
                })
                .bg(if selected {
                    rgba(crate::theme::ACCENT)
                } else {
                    rgba(crate::theme::BG_RAISED)
                })
                .text_color(rgba(0xffffffff))
        };
        let rail_badge = |count: usize| {
            div()
                .absolute()
                .top(gpui::px(-2.0))
                .right(gpui::px(-6.0))
                .min_w(gpui::px(18.0))
                .h(gpui::px(18.0))
                .px_1()
                .rounded_full()
                .bg(rgba(crate::theme::DANGER))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgba(0xffffffff))
                        .child(count.to_string()),
                )
        };

        // Direct messages home button.
        let mut direct_circle = rail_circle(self.mode == HomeMode::Direct)
            .id("mode-direct")
            .on_click(cx.listener(|screen, _, _, cx| screen.enter_direct_mode(cx)))
            .child(div().text_lg().child("@"));
        let direct_badge = self.pending_welcome_count
            + usize::try_from(unread_total_for_kind(&self.unread_counts, "direct")).unwrap_or(0);
        if direct_badge > 0 {
            direct_circle = direct_circle.child(rail_badge(direct_badge));
        }
        direct_circle = direct_circle.child(
            div()
                .absolute()
                .left(gpui::px(-12.0))
                .top(gpui::px(4.0))
                .w(gpui::px(4.0))
                .h(if self.mode == HomeMode::Direct {
                    gpui::px(40.0)
                } else if direct_badge > 0 {
                    gpui::px(20.0)
                } else {
                    gpui::px(16.0)
                })
                .rounded_full()
                .bg(if self.mode == HomeMode::Direct || direct_badge > 0 {
                    rgba(0xffffffff)
                } else {
                    rgba(0x00000000)
                }),
        );
        mode_column = mode_column.child(div().relative().child(direct_circle));

        // Groups button.
        let mut groups_circle = rail_circle(self.mode == HomeMode::Groups)
            .id("mode-groups")
            .on_click(cx.listener(|screen, _, _, cx| screen.enter_groups_mode(cx)))
            .child(div().text_lg().child("G"));
        let group_badge = self.pending_group_count
            + usize::try_from(unread_total_for_kind(&self.unread_counts, "group")).unwrap_or(0);
        if group_badge > 0 {
            groups_circle = groups_circle.child(rail_badge(group_badge));
        }
        groups_circle = groups_circle.child(
            div()
                .absolute()
                .left(gpui::px(-12.0))
                .top(gpui::px(4.0))
                .w(gpui::px(4.0))
                .h(if self.mode == HomeMode::Groups {
                    gpui::px(40.0)
                } else if group_badge > 0 {
                    gpui::px(20.0)
                } else {
                    gpui::px(16.0)
                })
                .rounded_full()
                .bg(if self.mode == HomeMode::Groups || group_badge > 0 {
                    rgba(0xffffffff)
                } else {
                    rgba(0x00000000)
                }),
        );
        mode_column = mode_column.child(div().relative().child(groups_circle));

        mode_column = mode_column.child(
            div()
                .w(gpui::px(32.0))
                .h(gpui::px(2.0))
                .rounded_full()
                .bg(rgba(crate::theme::BORDER_STRONG)),
        );

        // Server circles.
        for server in &self.servers {
            let server_id = server.id.clone();
            let selected = self.mode == HomeMode::Servers
                && self.selected_server_id.as_deref() == Some(server.id.as_str());
            let initials: String = server
                .name
                .split_whitespace()
                .take(2)
                .filter_map(|word| word.chars().next())
                .collect::<String>()
                .to_uppercase();
            let label = if initials.is_empty() {
                "#".to_string()
            } else {
                initials
            };
            let mut circle = rail_circle(selected)
                .id(format!("rail-server-{}", server.id))
                .on_click(cx.listener(move |screen, _, _, cx| {
                    screen.enter_servers_mode(cx);
                    screen.select_server(server_id.clone(), cx)
                }))
                .child(
                    if let Some(image) = server
                        .icon_file_id
                        .as_ref()
                        .and_then(|fid| self.avatar_images.get(fid))
                    {
                        div()
                            .w(gpui::px(48.0))
                            .h(gpui::px(48.0))
                            .overflow_hidden()
                            .child(
                                gpui::img(gpui::ImageSource::Render(image.clone()))
                                    .w(gpui::px(48.0))
                                    .h(gpui::px(48.0)),
                            )
                            .into_any_element()
                    } else {
                        div().text_base().child(label).into_any_element()
                    },
                );
            let unread_count = self
                .server_unread_counts
                .get(&server.id)
                .copied()
                .unwrap_or(0);
            circle = circle.child(
                div()
                    .absolute()
                    .left(gpui::px(-12.0))
                    .top(gpui::px(4.0))
                    .w(gpui::px(4.0))
                    .h(if selected {
                        gpui::px(40.0)
                    } else if unread_count > 0 {
                        gpui::px(20.0)
                    } else {
                        gpui::px(16.0)
                    })
                    .rounded_full()
                    .bg(if selected || unread_count > 0 {
                        rgba(0xffffffff)
                    } else {
                        rgba(0x00000000)
                    }),
            );
            if let Some(count) = self.server_unread_counts.get(&server.id) {
                if *count > 0 {
                    circle = circle.child(rail_badge(*count as usize));
                }
            }
            mode_column = mode_column.child(div().relative().child(circle));
        }

        // Add-server button toggles the creation form in the channel column.
        mode_column = mode_column.child(
            rail_circle(false)
                .id("new-server-toggle")
                .text_color(rgba(crate::theme::SUCCESS))
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.enter_servers_mode(cx);
                    screen.show_new_server = !screen.show_new_server;
                    screen.show_join = false;
                    screen.show_new_channel = false;
                    screen.show_new_category = false;
                    screen.show_new_thread = false;
                    screen.show_server_menu = false;
                    screen.new_channel_category_id = None;
                    cx.notify();
                }))
                .child(div().text_xl().child("+")),
        );

        mode_column = mode_column.child(
            rail_circle(false)
                .id("toggle-saved")
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.show_saved = !screen.show_saved;
                    if screen.show_saved {
                        screen.load_saved_messages();
                    }
                    cx.notify();
                }))
                .child(app_icon("bookmark", 20.0)),
        );

        mode_column = mode_column.child(div().flex_1()).child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .pb_3()
                .child(
                    div()
                        .relative()
                        .child(
                            if let Some(image) = self
                                .avatar_files
                                .get(&self.current_user_id)
                                .and_then(|fid| self.avatar_images.get(fid))
                            {
                                div()
                                    .w(gpui::px(40.0))
                                    .h(gpui::px(40.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .child(
                                        gpui::img(gpui::ImageSource::Render(image.clone()))
                                            .w(gpui::px(40.0))
                                            .h(gpui::px(40.0)),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .w(gpui::px(40.0))
                                    .h(gpui::px(40.0))
                                    .rounded_full()
                                    .bg(rgba(author_color(&self.current_user_id)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(rgba(0xffffffff))
                                    .child("Y")
                                    .into_any_element()
                            },
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(gpui::px(0.0))
                                .right(gpui::px(0.0))
                                .w(gpui::px(12.0))
                                .h(gpui::px(12.0))
                                .rounded_full()
                                .bg(rgba(crate::theme::SUCCESS))
                                .border_2()
                                .border_color(rgba(crate::theme::BG_RAIL)),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgba(crate::theme::TEXT_SECONDARY))
                        .child("You"),
                )
                .child(
                    if let Some(status) = self.user_statuses.get(&self.current_user_id) {
                        div()
                            .text_xs()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .child(status.clone())
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    },
                ),
        );
        let mut direct_results = div().flex().flex_col().gap_1();
        for user in &self.search_results {
            let peer = user.clone();
            direct_results = direct_results.child(
                div()
                    .id(format!("peer-{}", user.id))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff11))
                    .on_click(
                        cx.listener(move |screen, _, _, cx| screen.select_peer(peer.clone(), cx)),
                    )
                    .child(format!("{} (@{})", user.display_name, user.username)),
            );
        }

        let mut direct_devices = div().flex().flex_col().gap_1();
        if let Some(peer) = &self.selected_peer {
            direct_devices = direct_devices.child(
                div()
                    .text_sm()
                    .text_color(rgba(0xa6adc8ff))
                    .child(format!("Devices for @{}", peer.username)),
            );
            for device in &self.peer_devices {
                let device_id = device.id.clone();
                direct_devices = direct_devices.child(
                    div()
                        .id(format!("start-conversation-{}", device.id))
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0x5865f2ff))
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.start_conversation_with_device(device_id.clone(), cx)
                        }))
                        .child(format!("{} - start conversation", device.name)),
                );
            }
        }

        let mut conversation_list = div().flex().flex_col().gap_1();
        for item in &self.direct_conversations {
            let selected =
                self.selected_conversation_id.as_deref() == Some(item.conversation_id.as_str());
            let clicked = item.clone();
            let item_unread = self.unread_for("direct", &item.conversation_id);
            let close_id = item.conversation_id.clone();
            let hover_conversation_id = item.conversation_id.clone();
            conversation_list = conversation_list.child(
                div()
                    .id(format!("conversation-{}", item.conversation_id))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .font_weight(if item_unread > 0 || selected {
                        gpui::FontWeight::BOLD
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .bg(if selected {
                        rgba(0xffffff14)
                    } else {
                        rgba(0x00000000)
                    })
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        screen.select_conversation(clicked.clone(), cx)
                    }))
                    .on_hover(cx.listener(move |screen, hovered, _, cx| {
                        if *hovered {
                            screen.hovered_conversation = Some(hover_conversation_id.clone());
                        } else if screen.hovered_conversation.as_deref()
                            == Some(hover_conversation_id.as_str())
                        {
                            screen.hovered_conversation = None;
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .child(self.avatar_element(&item.peer_user_id, &item.peer_display_name))
                            .child(
                                div()
                                    .absolute()
                                    .bottom(gpui::px(0.0))
                                    .right(gpui::px(0.0))
                                    .w(gpui::px(14.0))
                                    .h(gpui::px(14.0))
                                    .rounded_full()
                                    .bg(rgba(if self.online_users.contains(&item.peer_user_id) {
                                        crate::theme::SUCCESS
                                    } else {
                                        crate::theme::TEXT_MUTED
                                    }))
                                    .border_2()
                                    .border_color(rgba(crate::theme::BG_PANEL)),
                            ),
                    )
                    .child(div().flex_1().child(if item_unread > 0 {
                        format!("{} ({})", item.peer_display_name, item_unread)
                    } else {
                        item.peer_display_name.clone()
                    }))
                    .child(
                        if self.hovered_conversation.as_deref()
                            == Some(item.conversation_id.as_str())
                        {
                            div()
                                .id(format!("close-conversation-{}", item.conversation_id))
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .cursor_pointer()
                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    cx.stop_propagation();
                                    screen.close_direct_conversation_action(close_id.clone(), cx)
                                }))
                                .child("\u{00d7}")
                                .into_any_element()
                        } else {
                            div().into_any_element()
                        },
                    ),
            );
        }

        let selected_direct_peer_name = self
            .selected_conversation_id
            .as_ref()
            .and_then(|id| {
                self.direct_conversations
                    .iter()
                    .find(|item| &item.conversation_id == id)
            })
            .map(|item| item.peer_display_name.clone())
            .or_else(|| {
                self.selected_peer
                    .as_ref()
                    .map(|peer| peer.display_name.clone())
            });

        let mut direct_left = div()
            .bg(rgba(crate::theme::BG_PANEL))
            .w(gpui::px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .px_2()
            .pt_4()
            .border_r_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .id("new-dm-toggle")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(crate::theme::BG_INPUT))
                    .text_sm()
                    .text_color(rgba(crate::theme::TEXT_MUTED))
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.show_new_dm = !screen.show_new_dm;
                        cx.notify();
                    }))
                    .child(app_icon("search", 14.0))
                    .child("Find or start a conversation"),
            );
        direct_left = direct_left.child(
            div()
                .id("nav-friends")
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .bg(if self.show_friends {
                    rgba(0xffffff14)
                } else {
                    rgba(0x00000000)
                })
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.show_friends = true;
                    screen.selected_conversation_id = None;
                    cx.notify();
                }))
                .child(app_icon("users", 18.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(if self.show_friends {
                            gpui::FontWeight::BOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .child("Friends"),
                ),
        );
        direct_left = direct_left.child(
            div()
                .id("nav-nitro")
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .bg(if self.show_nitro {
                    rgba(0xffffff14)
                } else {
                    rgba(0x00000000)
                })
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.show_friends = false;
                    screen.show_nitro = false;
                    screen.show_shop = false;
                    screen.show_nitro = true;
                    screen.selected_conversation_id = None;
                    cx.notify();
                }))
                .child(app_icon("gem", 18.0))
                .child(div().text_sm().child("Nitro")),
        );
        direct_left = direct_left.child(
            div()
                .id("nav-shop")
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .bg(if self.show_shop {
                    rgba(0xffffff14)
                } else {
                    rgba(0x00000000)
                })
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.show_friends = false;
                    screen.show_nitro = false;
                    screen.show_shop = false;
                    screen.show_shop = true;
                    screen.selected_conversation_id = None;
                    cx.notify();
                }))
                .child(app_icon("shopping-bag", 18.0))
                .child(div().text_sm().child("Shop")),
        );
        if self.show_new_dm {
            direct_left = direct_left
                .child(labelled_field("Username", self.search_input.clone()))
                .child(
                    div()
                        .id("search-users")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0x5865f2ff))
                        .on_click(cx.listener(|screen, _, _, cx| screen.search_users(cx)))
                        .child("Search"),
                )
                .child(direct_results)
                .child(direct_devices);
        }

        if self.pending_welcome_count > 0 {
            direct_left = direct_left.child(
                div()
                    .id("join-pending-welcome")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffcc66ff))
                    .text_color(rgba(0x1e1e2eff))
                    .on_click(cx.listener(|screen, _, _, cx| screen.join_pending_welcome(cx)))
                    .child(format!(
                        "Join pending conversation ({})",
                        self.pending_welcome_count
                    )),
            );
        }

        if self.selected_conversation_id.is_some() && self.show_new_dm {
            direct_left = direct_left.child(
                div()
                    .id("add-another-device")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffffff22))
                    .on_click(cx.listener(|screen, _, _, cx| screen.add_another_device(cx)))
                    .child("Add another device"),
            );
        }

        let mut group_list = div().flex().flex_col().gap_1();
        for group in &self.groups {
            let selected = self.selected_group_id.as_deref() == Some(group.id.as_str());
            let clicked = group.clone();
            let group_unread = self.unread_for("group", &group.id);
            let close_group_id = group.id.clone();
            let hover_group_id = group.id.clone();
            group_list =
                group_list.child(
                    div()
                        .id(format!("group-{}", group.id))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .font_weight(if group_unread > 0 || selected {
                            gpui::FontWeight::BOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .bg(if selected {
                            rgba(0xffffff14)
                        } else {
                            rgba(0x00000000)
                        })
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.select_group(clicked.clone(), cx)
                        }))
                        .on_hover(cx.listener(move |screen, hovered, _, cx| {
                            if *hovered {
                                screen.hovered_conversation = Some(hover_group_id.clone());
                            } else if screen.hovered_conversation.as_deref()
                                == Some(hover_group_id.as_str())
                            {
                                screen.hovered_conversation = None;
                            }
                            cx.notify();
                        }))
                        .child(avatar_circle(&group.id, &group.name))
                        .child(div().flex_1().child(if group_unread > 0 {
                            format!(
                                "{} ({}) \u{00b7} {}",
                                group.name, group.participant_count, group_unread
                            )
                        } else {
                            format!("{} ({})", group.name, group.participant_count)
                        }))
                        .child(
                            if self.hovered_conversation.as_deref() == Some(group.id.as_str()) {
                                div()
                                    .id(format!("close-group-{}", group.id))
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                        cx.stop_propagation();
                                        screen.close_group_action(close_group_id.clone(), cx)
                                    }))
                                    .child("\u{00d7}")
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            },
                        ),
                );
        }
        if self.groups.is_empty() {
            group_list = group_list.child(
                div()
                    .text_sm()
                    .text_color(rgba(0xa6adc8ff))
                    .child("No groups yet"),
            );
        }

        let selected_group_name = self
            .selected_group_id
            .as_ref()
            .and_then(|id| self.groups.iter().find(|group| &group.id == id))
            .map(|group| group.name.clone());

        let mut group_left = div()
            .bg(rgba(crate::theme::BG_PANEL))
            .w(gpui::px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .px_2()
            .pt_4()
            .border_r_1()
            .border_color(rgba(0xffffff22))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px_3()
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .child("GROUP DMS"),
                    )
                    .child(
                        div()
                            .id("new-group-toggle")
                            .px_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .text_color(rgba(crate::theme::TEXT_MUTED))
                            .on_click(cx.listener(|screen, _, _, cx| {
                                screen.show_new_group = !screen.show_new_group;
                                cx.notify();
                            }))
                            .child("+"),
                    ),
            );
        if self.show_new_group {
            group_left = group_left
                .child(labelled_field("Name", self.group_name_input.clone()))
                .child(labelled_field(
                    "Member user IDs (comma separated)",
                    self.group_members_input.clone(),
                ))
                .child(
                    div()
                        .id("create-group")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0x5865f2ff))
                        .on_click(cx.listener(|screen, _, _, cx| screen.create_group_from_form(cx)))
                        .child("Create group"),
                );
        }

        if self.pending_group_count > 0 {
            group_left = group_left.child(
                div()
                    .id("join-pending-group")
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgba(0xffcc66ff))
                    .text_color(rgba(0x1e1e2eff))
                    .on_click(cx.listener(|screen, _, _, cx| screen.join_pending_group(cx)))
                    .child(format!("Join pending group ({})", self.pending_group_count)),
            );
        }

        group_left = group_left.child(group_list);

        if self.selected_group_id.is_some() && self.show_group_manage {
            group_left = group_left
                .child(labelled_field(
                    "Add member by user ID",
                    self.group_new_member_input.clone(),
                ))
                .child(
                    div()
                        .id("add-group-member")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(crate::theme::ACCENT))
                        .text_center()
                        .on_click(
                            cx.listener(|screen, _, _, cx| screen.add_member_to_selected_group(cx)),
                        )
                        .child("Add member"),
                )
                .child(
                    div()
                        .id("leave-group")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(crate::theme::DANGER))
                        .text_center()
                        .on_click(cx.listener(|screen, _, _, cx| {
                            let user_id = screen.current_user_id.clone();
                            screen.remove_member_from_selected_group(user_id, cx)
                        }))
                        .child("Leave group"),
                )
                .child(labelled_field(
                    "Rename group to",
                    self.rename_group_input.clone(),
                ))
                .child(
                    div()
                        .id("rename-group")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgba(0xffffff22))
                        .text_center()
                        .on_click(cx.listener(|screen, _, _, cx| screen.rename_selected_group(cx)))
                        .child("Rename group"),
                );
            for member in &self.group_members {
                if member.user_id != self.current_user_id {
                    let remove_id = member.user_id.clone();
                    group_left = group_left.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .child(div().flex_1().text_sm().child(member.display_name.clone()))
                            .child(
                                div()
                                    .id(format!("remove-member-{}", member.user_id))
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(rgba(0xff5555ff))
                                    .text_xs()
                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                        screen.remove_member_from_selected_group(
                                            remove_id.clone(),
                                            cx,
                                        )
                                    }))
                                    .child("Remove"),
                            ),
                    );
                }
            }
        }

        group_left = group_left.child(div().flex_1()).child(self.user_panel(cx));

        let mut group_main = div().flex_1().h_full().flex().flex_col().child(
            div()
                .w_full()
                .px_4()
                .py_2()
                .pt(gpui::px(7.0))
                .border_b_1()
                .border_color(rgba(0xffffff22))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(div().flex_1().text_xl().child(match &selected_group_name {
                    Some(name) => name.clone(),
                    None => "Select a group".to_string(),
                }))
                .child(
                    div()
                        .id("toggle-pinned-group")
                        .tooltip({
                            let label: String = "Pins".to_string();
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.show_pinned {
                            rgba(crate::theme::ACCENT)
                        } else {
                            rgba(crate::theme::BG_RAISED)
                        })
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_pinned = !screen.show_pinned;
                            if screen.show_pinned {
                                screen.load_pins();
                            }
                            cx.notify();
                        }))
                        .child(app_icon("pin", 20.0)),
                )
                .child(
                    div()
                        .id("toggle-search")
                        .tooltip({
                            let label: String = "Search".to_string();
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.show_search {
                            rgba(crate::theme::ACCENT)
                        } else {
                            rgba(crate::theme::BG_RAISED)
                        })
                        .text_sm()
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_search = !screen.show_search;
                            cx.notify();
                        }))
                        .child(app_icon("search", 20.0)),
                )
                .child(
                    div()
                        .id("start-group-call")
                        .tooltip({
                            let label: String = if self.active_call_kind.as_deref() == Some("group")
                            {
                                "End call".to_string()
                            } else {
                                "Call".to_string()
                            };
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.active_call_kind.as_deref() == Some("group") {
                            rgba(crate::theme::DANGER)
                        } else {
                            rgba(0xffffff22)
                        })
                        .text_sm()
                        .on_click(cx.listener(|screen, _, _, cx| {
                            if screen.active_call_kind.as_deref() == Some("group") {
                                screen.hangup_call(cx)
                            } else {
                                screen.start_context_call("group", cx)
                            }
                        }))
                        .child(app_icon("phone", 20.0)),
                )
                .child(
                    div()
                        .id("toggle-group-members")
                        .tooltip({
                            let label: String = "Members".to_string();
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.show_members {
                            rgba(crate::theme::ACCENT)
                        } else {
                            rgba(crate::theme::BG_RAISED)
                        })
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_members = !screen.show_members;
                            cx.notify();
                        }))
                        .child(app_icon("users", 20.0)),
                )
                .child(
                    div()
                        .id("toggle-group-manage")
                        .tooltip({
                            let label: String = "Group settings".to_string();
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.show_group_manage {
                            rgba(crate::theme::ACCENT)
                        } else {
                            rgba(crate::theme::BG_RAISED)
                        })
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_group_manage = !screen.show_group_manage;
                            cx.notify();
                        }))
                        .child(app_icon("sliders", 20.0)),
                )
                .child(
                    div()
                        .id("toggle-inbox")
                        .tooltip({
                            let label: String = "Inbox".to_string();
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.show_inbox {
                            rgba(crate::theme::ACCENT)
                        } else {
                            rgba(crate::theme::BG_RAISED)
                        })
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_inbox = !screen.show_inbox;
                            cx.notify();
                        }))
                        .child(app_icon("inbox", 20.0)),
                )
                .child(
                    div()
                        .id("toggle-help")
                        .tooltip({
                            let label: String = "Help".to_string();
                            move |_window, cx| {
                                let label = label.clone();
                                cx.new(move |_| TooltipText(label)).into()
                            }
                        })
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if self.show_shortcuts {
                            rgba(crate::theme::ACCENT)
                        } else {
                            rgba(crate::theme::BG_RAISED)
                        })
                        .on_click(cx.listener(|screen, _, _, cx| {
                            screen.show_shortcuts = !screen.show_shortcuts;
                            cx.notify();
                        }))
                        .child(app_icon("help", 20.0)),
                ),
        );

        group_main = group_main.child(if self.active_call_kind.as_deref() == Some("group") {
            self.call_bar(cx).into_any_element()
        } else {
            div().into_any_element()
        });
        group_main = group_main.child(if self.show_search {
            div()
                .flex()
                .flex_col()
                .child(self.search_row(cx))
                .child(self.search_results_list(cx))
                .into_any_element()
        } else {
            div().into_any_element()
        });

        let group_layout =
            div()
                .flex()
                .flex_row()
                .flex_1()
                .h_full()
                .child(group_left)
                .child(
                    group_main
                        .child(
                            if !self.history_exhausted && !self.group_messages.is_empty() {
                                self.older_messages_button(cx).into_any_element()
                            } else {
                                div().into_any_element()
                            },
                        )
                        .child(
                            div()
                                .flex_1()
                                .pt_4()
                                .child(if self.group_messages.is_empty() {
                                    div()
                                        .px_4()
                                        .py_3()
                                        .text_color(rgba(0xa6adc8ff))
                                        .child("No encrypted messages yet")
                                        .into_any_element()
                                } else {
                                    uniform_list(
                                        "group-messages",
                                        self.group_messages.len(),
                                        cx.processor(|screen, range, _window, cx| {
                                            let mut items = Vec::new();
                                            let boundary_ix =
                                                screen.unread_boundary_ms.and_then(|boundary| {
                                                    let created: Vec<i64> = screen
                                                        .group_messages
                                                        .iter()
                                                        .map(|message| message.created_at_ms)
                                                        .collect();
                                                    first_unread_render_index(&created, boundary)
                                                });
                                            for ix in range {
                                                let Some(message): Option<&GroupMessageSummary> =
                                                    screen
                                                        .group_messages
                                                        .get(screen.group_messages.len() - 1 - ix)
                                                else {
                                                    continue;
                                                };
                                                let author = screen
                                                    .group_members
                                                    .iter()
                                                    .find(|member| {
                                                        member.user_id == message.sender_user_id
                                                    })
                                                    .map(|member| member.display_name.clone())
                                                    .unwrap_or_else(|| {
                                                        message
                                                            .sender_user_id
                                                            .chars()
                                                            .take(8)
                                                            .collect()
                                                    });
                                                let body = screen
                                                    .group_plaintext
                                                    .get(&message.id)
                                                    .cloned()
                                                    .unwrap_or_else(|| {
                                                        "[encrypted message]".to_string()
                                                    });
                                                let quote = screen.quote_element(
                                                    "group",
                                                    message.reply_to_id.as_deref(),
                                                    cx,
                                                );
                                                let chips = screen.reaction_row(
                                                    "group",
                                                    &message.conversation_id.clone(),
                                                    &message.id.clone(),
                                                    &body.clone(),
                                                    cx,
                                                );
                                                let previous: Option<
                                                    &discord_core::groups::GroupMessageSummary,
                                                > = if ix > 0 {
                                                    Some(
                                                        &screen.group_messages
                                                            [screen.group_messages.len() - ix],
                                                    )
                                                } else {
                                                    None
                                                };
                                                let grouped = previous.is_some_and(|prev| {
                                                    should_group(
                                                        &prev.sender_user_id,
                                                        prev.created_at_ms,
                                                        &message.sender_user_id,
                                                        message.created_at_ms,
                                                        message.reply_to_id.is_some(),
                                                    )
                                                });
                                                let mut content =
                                                    div().flex().flex_col().gap_1().flex_1();

                                                if previous.is_none()
                                                    || previous.is_some_and(|prev| {
                                                        day_number(prev.created_at_ms)
                                                            != day_number(message.created_at_ms)
                                                    })
                                                {
                                                    content = content.child(day_header(
                                                        message.created_at_ms,
                                                        now_ms(),
                                                    ));
                                                }
                                                if boundary_ix == Some(ix) {
                                                    content = content.child(unread_divider());
                                                }
                                                if !grouped {
                                                    content = content.child(author_line(
                                                        &message.sender_user_id,
                                                        author.clone(),
                                                        message.created_at_ms,
                                                        message.edited_at_ms,
                                                        screen
                                                            .server_members
                                                            .iter()
                                                            .find(|m| {
                                                                m.user_id == message.sender_user_id
                                                            })
                                                            .and_then(|m| m.color),
                                                    ));
                                                }
                                                let dbl_body = body.clone();
                                                let render_body = dbl_body.clone();
                                                let dbl_id = message.id.clone();
                                                let body_element: gpui::AnyElement = if message
                                                    .sender_user_id
                                                    == screen.current_user_id
                                                {
                                                    div()
                                                        .id(format!("body-{}", message.id))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(
                                                            move |screen, event, _, cx| {
                                                                if let gpui::ClickEvent::Mouse(
                                                                    mouse,
                                                                ) = event
                                                                {
                                                                    if is_double_click_count(
                                                                        mouse.down.click_count,
                                                                    ) {
                                                                        screen.start_edit(
                                                                            dbl_id.clone(),
                                                                            dbl_body.clone(),
                                                                            cx,
                                                                        );
                                                                    }
                                                                }
                                                            },
                                                        ))
                                                        .child(screen.message_body_element(
                                                            &render_body,
                                                            &message.id,
                                                            cx,
                                                        ))
                                                        .into_any_element()
                                                } else {
                                                    screen
                                                        .message_body_element(
                                                            &body,
                                                            &message.id,
                                                            cx,
                                                        )
                                                        .into_any_element()
                                                };
                                                content = content.child(quote).child(body_element);
                                                for file_id in &message.attachment_ids {
                                                    content =
                                                        content.child(screen.attachment_element(
                                                            file_id,
                                                            screen.group_mls_id.clone(),
                                                            cx,
                                                        ));
                                                }
                                                content = content.child(chips);
                                                if message.sender_user_id == screen.current_user_id
                                                    && screen.is_hovered(&message.id)
                                                {
                                                    if screen.editing_message_id.as_deref()
                                                        == Some(message.id.as_str())
                                                    {
                                                        content = content.child(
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
                                                                .id("save-group-edit")
                                                                .px_3()
                                                                .py_1()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0x5865f2ff))
                                                                .on_click(cx.listener(
                                                                    |screen, _, _, cx| {
                                                                        screen.save_group_edit(cx)
                                                                    },
                                                                ))
                                                                .child("Save"),
                                                        ),
                                                );
                                                    }
                                                }
                                                let toolbar =
                                                    if screen.is_hovered(&message.id) {
                                                        let t_id = message.id.clone();
                                                        let t_preview: String = body.clone();
                                                        let t_copy: String = body.clone();
                                                        let t_atts = message.attachment_ids.clone();
                                                        let t_source: Option<String> =
                                                            screen.group_mls_id.clone();
                                                        let t_context: String =
                                                            message.conversation_id.clone();
                                                        let t_is_saved = screen.is_saved_message(
                                                            "group", &t_context, &t_id,
                                                        );
                                                        let t_is_pinned = screen
                                                            .pinned_messages
                                                            .iter()
                                                            .any(|pin| pin.message_id == t_id);
                                                        let t_own = message.sender_user_id
                                                            == screen.current_user_id;
                                                        let reply_id = t_id.clone();
                                                        let reply_preview = t_preview.clone();
                                                        let save_id = t_id.clone();
                                                        let save_context = t_context.clone();
                                                        let copy_text = t_copy.clone();
                                                        let fwd_body = t_copy.clone();
                                                        let fwd_atts = t_atts.clone();
                                                        let fwd_source = t_source.clone();
                                                        let pin_id = t_id.clone();
                                                        let pin_context = t_context.clone();
                                                        let thread_id = t_id.clone();
                                                        let thread_body = t_preview.clone();
                                                        let edit_id = t_id.clone();
                                                        let edit_body = t_preview.clone();
                                                        let delete_id = t_id.clone();
                                                        let mut toolbar = div()
                                                .absolute()
                                                .top(gpui::px(-14.0))
                                                .right(gpui::px(16.0))
                                                .flex()
                                                .flex_row()
                                                .gap_1()
                                                .px_1()
                                                .py_0p5()
                                                .rounded_md()
                                                .bg(rgba(crate::theme::BG_RAISED))
                                                .border_1()
                                                .border_color(rgba(crate::theme::BORDER))
                                                .child(
                                                    div()
                                                        .id(format!("toolbar-reply-{}", message.id))
                                                        .tooltip({
                                                            let label: String = "Reply".to_string();
                                                            move |_window, cx| {
                                                                let label = label.clone();
                                                                cx.new(move |_| TooltipText(label))
                                                                    .into()
                                                            }
                                                        })
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .bg(rgba(0xffffff14))
                                                        .text_sm()
                                                        .on_click(cx.listener(
                                                            move |screen, _, _, cx| {
                                                                screen.replying_to_id =
                                                                    Some(reply_id.clone());
                                                                screen.replying_to_preview =
                                                                    reply_preview.clone();
                                                                screen.status = format!(
                                                                    "Replying to: {}",
                                                                    reply_preview
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(app_icon("reply", 18.0)),
                                                )
                                                .child(
                                                    div()
                                                        .id(format!("toolbar-save-{}", message.id))
                                                        .tooltip({
                                                            let label: String = if t_is_saved {
                                                                "Saved".to_string()
                                                            } else {
                                                                "Save".to_string()
                                                            };
                                                            move |_window, cx| {
                                                                let label = label.clone();
                                                                cx.new(move |_| TooltipText(label))
                                                                    .into()
                                                            }
                                                        })
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .bg(rgba(0xffffff14))
                                                        .text_sm()
                                                        .on_click(cx.listener(
                                                            move |screen, _, _, cx| {
                                                                screen.toggle_saved_message(
                                                                    "group".to_string(),
                                                                    save_context.clone(),
                                                                    save_id.clone(),
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(app_icon("bookmark", 18.0)),
                                                )
                                                .child(
                                                    div()
                                                        .id(format!("toolbar-copy-{}", message.id))
                                                        .tooltip({
                                                            let label: String = "Copy".to_string();
                                                            move |_window, cx| {
                                                                let label = label.clone();
                                                                cx.new(move |_| TooltipText(label))
                                                                    .into()
                                                            }
                                                        })
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .bg(rgba(0xffffff14))
                                                        .text_sm()
                                                        .on_click(cx.listener(
                                                            move |screen, _, _, cx| {
                                                                screen.copy_message_text(
                                                                    copy_text.clone(),
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(app_icon("copy", 18.0)),
                                                )
                                                .child(
                                                    div()
                                                        .id(format!(
                                                            "toolbar-forward-{}",
                                                            message.id
                                                        ))
                                                        .tooltip({
                                                            let label: String =
                                                                "Forward".to_string();
                                                            move |_window, cx| {
                                                                let label = label.clone();
                                                                cx.new(move |_| TooltipText(label))
                                                                    .into()
                                                            }
                                                        })
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .bg(rgba(0xffffff14))
                                                        .text_sm()
                                                        .on_click(cx.listener(
                                                            move |screen, _, _, cx| {
                                                                screen.begin_forwarding(
                                                                    ForwardingMessage {
                                                                        body: fwd_body.clone(),
                                                                        attachment_ids: fwd_atts
                                                                            .clone(),
                                                                        source_group_id: fwd_source
                                                                            .clone(),
                                                                    },
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(app_icon("forward", 18.0)),
                                                )
                                                .child(
                                                    div()
                                                        .id(format!("toolbar-pin-{}", message.id))
                                                        .tooltip({
                                                            let label: String = if t_is_pinned {
                                                                "Unpin".to_string()
                                                            } else {
                                                                "Pin".to_string()
                                                            };
                                                            move |_window, cx| {
                                                                let label = label.clone();
                                                                cx.new(move |_| TooltipText(label))
                                                                    .into()
                                                            }
                                                        })
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .bg(rgba(0xffffff14))
                                                        .text_sm()
                                                        .on_click(cx.listener(
                                                            move |screen, _, _, cx| {
                                                                screen.toggle_context_pin(
                                                                    "group".to_string(),
                                                                    pin_context.clone(),
                                                                    pin_id.clone(),
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(app_icon("pin", 20.0)),
                                                );

                                                        if t_own {
                                                            toolbar = toolbar.child(
                                                                div()
                                                                    .id(format!(
                                                                        "toolbar-edit-{}",
                                                                        message.id
                                                                    ))
                                                                    .tooltip({
                                                                        let label: String =
                                                                            "Edit".to_string();
                                                                        move |_window, cx| {
                                                                            let label =
                                                                                label.clone();
                                                                            cx.new(move |_| {
                                                                                TooltipText(label)
                                                                            })
                                                                            .into()
                                                                        }
                                                                    })
                                                                    .px_2()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .cursor_pointer()
                                                                    .bg(rgba(0xffffff14))
                                                                    .text_sm()
                                                                    .on_click(cx.listener(
                                                                        move |screen, _, _, cx| {
                                                                            screen.start_edit(
                                                                                edit_id.clone(),
                                                                                edit_body.clone(),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ))
                                                                    .child(app_icon(
                                                                        "pencil", 16.0,
                                                                    )),
                                                            );

                                                            toolbar = toolbar.child(
                                                    div()
                                                        .id(format!(
                                                            "toolbar-delete-{}",
                                                            message.id
                                                        ))
                                                        .tooltip({
                                                            let label: String =
                                                                "Delete".to_string();
                                                            move |_window, cx| {
                                                                let label = label.clone();
                                                                cx.new(move |_| TooltipText(label))
                                                                    .into()
                                                            }
                                                        })
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .cursor_pointer()
                                                        .bg(rgba(0xffffff14))
                                                        .text_sm()
                                                        .on_click(cx.listener(
                                                            move |screen, _, _, cx| {
                                                                screen.delete_group_message_action(
                                                                    delete_id.clone(),
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(app_icon("trash", 18.0)),
                                                );
                                                        }
                                                        toolbar
                                                    } else {
                                                        div()
                                                    };
                                                let hover_id = message.id.clone();
                                                items.push(
                                                    div()
                                                        .px_4()
                                                        .py_1()
                                                        .when(grouped, |div| div.py_0p5())
                                                        .relative()
                                                        .w_full()
                                                        .bg(if screen.is_hovered(&message.id) {
                                                            rgba(0xffffff08)
                                                        } else {
                                                            rgba(0x00000000)
                                                        })
                                                        .when(ix == 0, |div| div.mt_5())
                                                        .id(format!("row-{}", hover_id))
                                                        .on_hover(cx.listener(
                                                            move |screen, hovered, _, cx| {
                                                                if *hovered {
                                                                    screen.hovered_message =
                                                                        Some(hover_id.clone());
                                                                } else if screen
                                                                    .hovered_message
                                                                    .as_deref()
                                                                    == Some(hover_id.as_str())
                                                                {
                                                                    screen.hovered_message = None;
                                                                }
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .flex()
                                                        .flex_row()
                                                        .gap_3()
                                                        .child(if grouped {
                                                            if screen.is_hovered(&message.id) {
                                                                div()
                                                                    .w(gpui::px(40.0))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(rgba(crate::theme::TEXT_MUTED))
                                                                            .child(format_time_ms(message.created_at_ms)),
                                                                    )
                                                                    .into_any_element()
                                                            } else {
                                                                div().w(gpui::px(40.0)).into_any_element()
                                                            }
                                                        } else {
                                                            screen.avatar_element(
                                                                &message.sender_user_id,
                                                                &author,
                                                            )
                                                        })
                                                        .child(content)
                                                        .child(toolbar),
                                                );
                                            }
                                            items
                                        }),
                                    )
                                    .track_scroll(&self.group_messages_scroll)
                                    .h_full()
                                    .into_any_element()
                                }),
                        )
                        .child(self.forward_picker(cx))
                        .child(self.typing_line_element())
                        .child(
                            div()
                                .w_full()
                                .px_4()
                                .py_3()
                                .border_t_1()
                                .bg(rgba(crate::theme::BG_PANEL))
                                .border_color(rgba(0xffffff22))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(if self.show_attach_field {
                                    div()
                                        .pb_2()
                                        .child(labelled_field(
                                            "Attach file path (optional)",
                                            self.attach_path_input.clone(),
                                        ))
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .rounded_lg()
                                        .w_full()
                                        .bg(rgba(crate::theme::BG_COMPOSER))
                                        .px_2()
                                        .py_2()
                                        .child(
                                            div()
                                                .id("composer-attach")
                                                .w(gpui::px(28.0))
                                                .h(gpui::px(28.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.show_attach_field =
                                                        !screen.show_attach_field;
                                                    cx.notify();
                                                }))
                                                .child("+"),
                                        )
                                        .child(div().flex_1().child(self.group_composer.clone()))
                                        .child(
                                            div()
                                                .id("composer-gift")
                                            .tooltip({
                                                let label: String = "Gift a subscription".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.status = "Gifts are not available in this self-hosted build".to_string();
                                                    cx.notify();
                                                }))
                                                .child(app_icon("gift", 20.0)),
                                        )
                                        .child(
                                            div()
                                                .id("composer-gif")
                                            .tooltip({
                                                let label: String = "GIF".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.status = "GIF search is not available in this self-hosted build".to_string();
                                                    cx.notify();
                                                }))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).child("GIF")),
                                        )
                                        .child(
                                            div()
                                                .id("composer-sticker")
                                            .tooltip({
                                                let label: String = "Sticker".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.status = "Stickers are not available in this self-hosted build".to_string();
                                                    cx.notify();
                                                }))
                                                .child(app_icon("sticker", 20.0)),
                                        )
                                        .child(
                                            div()
                                                .id("composer-emoji")
                                            .tooltip({
                                                let label: String = "Emoji".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    let input = screen.group_composer.clone();
                                                    input.update(cx, |input, _| {
                                                        let current = input.content().to_string();
                                                        input.set_content(&format!("{current}\u{1f600}"));
                                                    });
                                                    cx.notify();
                                                }))
                                                .child(app_icon("smile", 20.0)),
                                        )
                                            .child(
                                                div()
                                                    .id("composer-apps")
                                                .tooltip({
                                                    let label: String = "Apps".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                    .px_1()
                                                    .py_1()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                                    .on_click(cx.listener(|screen, _, _, cx| {
                                                        screen.status =
                                                            "Apps are not available in this self-hosted build".to_string();
                                                        cx.notify();
                                                    }))
                                                    .child(app_icon("grid", 20.0)),
                                            )
                                ),
                        ),
                )
                .child(if self.show_members {
                    self.group_members_panel(cx).into_any_element()
                } else {
                    div().into_any_element()
                });

        let direct_layout = div()
            .flex()
            .flex_row()
            .flex_1()
            .h_full()
            .child(
                direct_left
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .px_3()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .child("DIRECT MESSAGES"),
                            )
                            .child(
                                div()
                                    .id("open-new-dm")
                                    .px_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.show_new_dm = !screen.show_new_dm;
                                        cx.notify();
                                    }))
                                    .child("+"),
                            ),
                    )
                    .child(conversation_list)
                    .child(div().flex_1())
                    .child(self.user_panel(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .px_4()
                            .py_2()
                            .pt(gpui::px(7.0))
                            .border_b_1()
                            .border_color(rgba(0xffffff22))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xl()
                                    .child(match &selected_direct_peer_name {
                                        Some(name) => name.clone(),
                                        None => "Select a conversation".to_string(),
                                    }),
                            )
                            .child(
                                div()
                                    .id("toggle-pinned-dm")
                                .tooltip({
                                    let label: String = "Pins".to_string();
                                    move |_window, cx| {
                                        let label = label.clone();
                                        cx.new(move |_| TooltipText(label)).into()
                                    }
                                })
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.show_pinned {
                                        rgba(crate::theme::ACCENT)
                                    } else {
                                        rgba(crate::theme::BG_RAISED)
                                    })
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.show_pinned = !screen.show_pinned;
                                        if screen.show_pinned {
                                            screen.load_pins();
                                        }
                                        cx.notify();
                                    }))
                                    .child(app_icon("pin", 20.0)),
                            )
                            .child(
                                div()
                                    .id("toggle-search")
                                    .tooltip({
                                        let label: String = "Search".to_string();
                                        move |_window, cx| {
                                            let label = label.clone();
                                            cx.new(move |_| TooltipText(label)).into()
                                        }
                                    })
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.show_search {
                                        rgba(crate::theme::ACCENT)
                                    } else {
                                        rgba(crate::theme::BG_RAISED)
                                    })
                                    .text_sm()
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.show_search = !screen.show_search;
                                        cx.notify();
                                    }))
                                    .child(app_icon("search", 20.0)),
                            )
                            .child(
                                div()
                                    .id("start-dm-call")
                                    .tooltip({
                                        let label: String = if self.active_call_kind.as_deref() == Some("direct") { "End call".to_string() } else { "Call".to_string() };
                                        move |_window, cx| {
                                            let label = label.clone();
                                            cx.new(move |_| TooltipText(label)).into()
                                        }
                                    })
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.active_call_kind.as_deref() == Some("direct") {
                                        rgba(crate::theme::DANGER)
                                    } else {
                                        rgba(0xffffff22)
                                    })
                                    .text_sm()
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        if screen.active_call_kind.as_deref() == Some("direct") {
                                            screen.hangup_call(cx)
                                        } else {
                                            screen.start_context_call("direct", cx)
                                        }
                                    }))
                                    .child(app_icon("phone", 20.0)),
                            )
                                .child(
                                    div()
                                        .id("toggle-inbox")
                                    .tooltip({
                                        let label: String = "Inbox".to_string();
                                        move |_window, cx| {
                                            let label = label.clone();
                                            cx.new(move |_| TooltipText(label)).into()
                                        }
                                    })
                                        .px_3()
                                        .py_1()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(if self.show_inbox {
                                            rgba(crate::theme::ACCENT)
                                        } else {
                                            rgba(crate::theme::BG_RAISED)
                                        })
                                        .on_click(cx.listener(|screen, _, _, cx| {
                                            screen.show_inbox = !screen.show_inbox;
                                            cx.notify();
                                        }))
                                        .child(app_icon("inbox", 20.0)),
                                )
                                .child(
                                    div()
                                        .id("toggle-help")
                                    .tooltip({
                                        let label: String = "Help".to_string();
                                        move |_window, cx| {
                                            let label = label.clone();
                                            cx.new(move |_| TooltipText(label)).into()
                                        }
                                    })
                                        .px_3()
                                        .py_1()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(if self.show_shortcuts {
                                            rgba(crate::theme::ACCENT)
                                        } else {
                                            rgba(crate::theme::BG_RAISED)
                                        })
                                        .on_click(cx.listener(|screen, _, _, cx| {
                                            screen.show_shortcuts = !screen.show_shortcuts;
                                            cx.notify();
                                        }))
                                        .child(app_icon("help", 20.0)),
                                )
                    )
                    .child(if self.active_call_kind.as_deref() == Some("direct") {
                        self.call_bar(cx).into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(if self.show_search {
                        div()
                            .flex()
                            .flex_col()
                            .child(self.search_row(cx))
                            .child(self.search_results_list(cx))
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(
                        if !self.history_exhausted && !self.direct_messages.is_empty() {
                            self.older_messages_button(cx).into_any_element()
                        } else {
                            div().into_any_element()
                        },
                    )
                    .child(div().flex_1().pt_4().child(if self.direct_messages.is_empty() {
                        div()
                            .px_4()
                            .py_3()
                            .text_color(rgba(0xa6adc8ff))
                            .child("No encrypted messages yet")
                            .into_any_element()
                    } else {
                        uniform_list(
                            "direct-messages",
                            self.direct_messages.len(),
                            cx.processor(|screen, range, _window, cx| {
                                let mut items = Vec::new();
                                let boundary_ix = screen.unread_boundary_ms.and_then(|boundary| {
                                    let created: Vec<i64> = screen
                                        .direct_messages
                                        .iter()
                                        .map(|message| message.created_at_ms)
                                        .collect();
                                    first_unread_render_index(&created, boundary)
                                });
                                for ix in range {
                                    let Some(message): Option<&DirectMessageSummary> = screen
                                        .direct_messages
                                        .get(screen.direct_messages.len() - 1 - ix)
                                    else {
                                        continue;
                                    };
                                    let author = if message.sender_user_id == screen.current_user_id
                                    {
                                        "You".to_string()
                                    } else {
                                        screen
                                            .selected_peer
                                            .as_ref()
                                            .map(|peer| peer.display_name.clone())
                                            .unwrap_or_else(|| {
                                                message.sender_user_id.chars().take(8).collect()
                                            })
                                    };
                                    let body = screen
                                        .direct_plaintext
                                        .get(&message.id)
                                        .cloned()
                                        .unwrap_or_else(|| "[encrypted message]".to_string());
                                    let quote = screen
                                        .quote_element("direct", message.reply_to_id.as_deref(), cx);
                                    let chips = screen.reaction_row(
                                        "direct",
                                        &message.conversation_id.clone(),
                                        &message.id.clone(),
                                        &body.clone(),
                                        cx,
                                    );
                                    let previous: Option<
                                        &discord_core::conversations::DirectMessageSummary,
                                    > = if ix > 0 {
                                        Some(
                                            &screen.direct_messages
                                                [screen.direct_messages.len() - ix],
                                        )
                                    } else {
                                        None
                                    };
                                    let grouped = previous.is_some_and(|prev| {
                                        should_group(
                                            &prev.sender_user_id,
                                            prev.created_at_ms,
                                            &message.sender_user_id,
                                            message.created_at_ms,
                                            message.reply_to_id.is_some(),
                                        )
                                    });
                                    let mut content = div().flex().flex_col().gap_1().flex_1();

                                    if previous.is_none()
                                        || previous.is_some_and(|prev| {
                                            day_number(prev.created_at_ms) != day_number(message.created_at_ms)
                                        })
                                    {
                                        content = content.child(day_header(message.created_at_ms, now_ms()));
                                    }
                                    if boundary_ix == Some(ix) {
                                        content = content.child(unread_divider());
                                    }
                                    if !grouped {
                                        content = content.child(author_line(
                                            &message.sender_user_id,
                                            author.clone(),
                                            message.created_at_ms,
                                            message.edited_at_ms,
                                            None,
));
                                    }
                                    let dbl_body = body.clone();
                                    let render_body = dbl_body.clone();
                                    let dbl_id = message.id.clone();
                                    let body_element: gpui::AnyElement = if message.sender_user_id == screen.current_user_id {
                                        div()
                                            .id(format!("body-{}", message.id))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |screen, event, _, cx| {
                                                if let gpui::ClickEvent::Mouse(mouse) = event {
                                                    if is_double_click_count(mouse.down.click_count) {
                                                        screen.start_edit(dbl_id.clone(), dbl_body.clone(), cx);
                                                    }
                                                }
                                            }))
                                            .child(screen.message_body_element(&render_body, &message.id, cx))
                                            .into_any_element()
                                    } else {
                                        screen.message_body_element(&body, &message.id, cx).into_any_element()
                                    };
                                    content = content.child(quote).child(body_element);
                                    for file_id in &message.attachment_ids {
                                        content = content.child(screen.attachment_element(file_id, screen.direct_group_id.clone(), cx));
                                    }
                                    content = content.child(chips);
                                    if message.sender_user_id == screen.current_user_id && screen.is_hovered(&message.id) {
                                        if screen.editing_message_id.as_deref()
                                            == Some(message.id.as_str())
                                        {
                                            content = content.child(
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
                                                            .id("save-direct-edit")
                                                            .px_3()
                                                            .py_1()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0x5865f2ff))
                                                            .on_click(cx.listener(
                                                                |screen, _, _, cx| {
                                                                    screen.save_direct_edit(cx)
                                                                },
                                                            ))
                                                            .child("Save"),
                                                    ),
                                            );
                                        }
                                    }
                                    let toolbar = if screen.is_hovered(&message.id) {
                                        let t_id = message.id.clone();
                                        let t_preview: String = body.clone();
                                        let t_copy: String = body.clone();
                                        let t_atts = message.attachment_ids.clone();
                                        let t_source: Option<String> = screen.direct_group_id.clone();
                                        let t_context: String = message.conversation_id.clone();
                                        let t_is_saved = screen.is_saved_message("direct", &t_context, &t_id);
                                        let t_is_pinned = screen.pinned_messages.iter().any(|pin| pin.message_id == t_id);
                                        let t_own = message.sender_user_id == screen.current_user_id;
                                        let reply_id = t_id.clone();
                                        let reply_preview = t_preview.clone();
                                        let save_id = t_id.clone();
                                        let save_context = t_context.clone();
                                        let copy_text = t_copy.clone();
                                        let fwd_body = t_copy.clone();
                                        let fwd_atts = t_atts.clone();
                                        let fwd_source = t_source.clone();
                                        let pin_id = t_id.clone();
                                        let pin_context = t_context.clone();
                                        let thread_id = t_id.clone();
                                        let thread_body = t_preview.clone();
                                        let edit_id = t_id.clone();
                                        let edit_body = t_preview.clone();
                                        let delete_id = t_id.clone();
                                        let mut toolbar = div()
                                                .absolute()
                                                .top(gpui::px(-14.0))
                                                .right(gpui::px(16.0))
                                                .flex()
                                                .flex_row()
                                                .gap_1()
                                                .px_1()
                                                .py_0p5()
                                                .rounded_md()
                                                .bg(rgba(crate::theme::BG_RAISED))
                                                .border_1()
                                                .border_color(rgba(crate::theme::BORDER))
                                                                                .child(
                                            div()
                                                .id(format!("toolbar-reply-{}", message.id))
                                                .tooltip({
                                                    let label: String = "Reply".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_2()
                                                .py_0p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(0xffffff14))
                                                .text_sm()
                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                    screen.replying_to_id = Some(reply_id.clone());
                                                    screen.replying_to_preview = reply_preview.clone();
                                                    screen.status = format!("Replying to: {}", reply_preview);
                                                    cx.notify();
                                                }))
                                                .child(app_icon("reply", 18.0)),
                                        )

                                        .child(
                                            div()
                                                .id(format!("toolbar-save-{}", message.id))
                                                .tooltip({
                                                    let label: String = if t_is_saved { "Saved".to_string() } else { "Save".to_string() };
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_2()
                                                .py_0p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(0xffffff14))
                                                .text_sm()
                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                    screen.toggle_saved_message("direct".to_string(), save_context.clone(), save_id.clone(), cx);
                                                }))
                                                .child(app_icon("bookmark", 18.0)),
                                        )

                                        .child(
                                            div()
                                                .id(format!("toolbar-copy-{}", message.id))
                                                .tooltip({
                                                    let label: String = "Copy".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_2()
                                                .py_0p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(0xffffff14))
                                                .text_sm()
                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                    screen.copy_message_text(copy_text.clone(), cx);
                                                }))
                                                .child(app_icon("copy", 18.0)),
                                        )

                                        .child(
                                            div()
                                                .id(format!("toolbar-forward-{}", message.id))
                                                .tooltip({
                                                    let label: String = "Forward".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_2()
                                                .py_0p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(0xffffff14))
                                                .text_sm()
                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                    screen.begin_forwarding(
                                                        ForwardingMessage {
                                                            body: fwd_body.clone(),
                                                            attachment_ids: fwd_atts.clone(),
                                                            source_group_id: fwd_source.clone(),
                                                        },
                                                        cx,
                                                    );
                                                }))
                                                .child(app_icon("forward", 18.0)),
                                        )

                                        .child(
                                            div()
                                                .id(format!("toolbar-pin-{}", message.id))
                                                .tooltip({
                                                    let label: String = if t_is_pinned { "Unpin".to_string() } else { "Pin".to_string() };
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_2()
                                                .py_0p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(0xffffff14))
                                                .text_sm()
                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                    screen.toggle_context_pin("direct".to_string(), pin_context.clone(), pin_id.clone(), cx);
                                                }))
                                                .child(app_icon("pin", 20.0)),
                                        );

                                        if t_own {
                                            toolbar = toolbar.child(
                                                div()
                                                    .id(format!("toolbar-edit-{}", message.id))
                                                    .tooltip({
                                                        let label: String = "Edit".to_string();
                                                        move |_window, cx| {
                                                            let label = label.clone();
                                                            cx.new(move |_| TooltipText(label)).into()
                                                        }
                                                    })
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .bg(rgba(0xffffff14))
                                                    .text_sm()
                                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                                        screen.start_edit(edit_id.clone(), edit_body.clone(), cx);
                                                    }))
                                                    .child(app_icon("pencil", 18.0)),
                                            );

                                            toolbar = toolbar.child(
                                                div()
                                                    .id(format!("toolbar-delete-{}", message.id))
                                                    .tooltip({
                                                        let label: String = "Delete".to_string();
                                                        move |_window, cx| {
                                                            let label = label.clone();
                                                            cx.new(move |_| TooltipText(label)).into()
                                                        }
                                                    })
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .bg(rgba(0xffffff14))
                                                    .text_sm()
                                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                                        screen.delete_direct_message_action(delete_id.clone(), cx);
                                                    }))
                                                    .child(app_icon("trash", 18.0)),
                                            );

                                        }
                                        toolbar
                                    } else {
                                        div()
                                    };
                                    let hover_id = message.id.clone();
                                    items.push(
                                        div()
                                            .px_4()
                                            .py_1()
                                            .when(grouped, |div| div.py_0p5())
                                        .relative()
                                            .w_full()
                                            .bg(if screen.is_hovered(&message.id) {
                                                rgba(0xffffff08)
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .when(ix == 0, |div| div.mt_5())
                                            .id(format!("row-{}", hover_id))
                                            .on_hover(cx.listener(move |screen, hovered, _, cx| {
                                                if *hovered {
                                                    screen.hovered_message = Some(hover_id.clone());
                                                } else if screen.hovered_message.as_deref() == Some(hover_id.as_str()) {
                                                    screen.hovered_message = None;
                                                }
                                                cx.notify();
                                            }))
                                            .flex()
                                            .flex_row()
                                            .gap_3()
                                            .child(if grouped {
                                                if screen.is_hovered(&message.id) {
                                                    div()
                                                        .w(gpui::px(40.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                                .child(format_time_ms(message.created_at_ms)),
                                                        )
                                                        .into_any_element()
                                                } else {
                                                    div().w(gpui::px(40.0)).into_any_element()
                                                }
                                            } else {
                                                screen.avatar_element(&message.sender_user_id, &author)
                                            })
                                            .child(content)
                                            .child(toolbar),
                                    );
                                }
                                items
                            }),
                        )
                        .track_scroll(&self.direct_messages_scroll)
                        .h_full()
                        .into_any_element()
                    }))
                    .child(self.forward_picker(cx))
                    .child(self.typing_line_element())
                    .child(
                        div()
                            .w_full()
                            .px_4()
                            .py_3()
                            .border_t_1()
                            .bg(rgba(crate::theme::BG_PANEL))
                            .border_color(rgba(0xffffff22))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(if self.show_attach_field {
                                div()
                                    .pb_2()
                                    .child(labelled_field(
                                        "Attach file path (optional)",
                                        self.attach_path_input.clone(),
                                    ))
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .rounded_lg()
                                    .w_full()
                                    .bg(rgba(crate::theme::BG_COMPOSER))
                                    .px_2()
                                    .py_2()
                                .child(
                                    div()
                                        .id("composer-attach")
                                        .w(gpui::px(28.0))
                                        .h(gpui::px(28.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .text_color(rgba(crate::theme::TEXT_MUTED))
                                        .on_click(cx.listener(|screen, _, _, cx| {{
                                            screen.show_attach_field = !screen.show_attach_field;
                                            cx.notify();
                                        }}))
                                        .child("+"),
                                )
                            .child(div().flex_1().child(self.dm_composer.clone()))
                            .child(
                                div()
                                    .id("composer-gift")
                                .tooltip({
                                    let label: String = "Gift a subscription".to_string();
                                    move |_window, cx| {
                                        let label = label.clone();
                                        cx.new(move |_| TooltipText(label)).into()
                                    }
                                })
                                    .px_1()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.status = "Gifts are not available in this self-hosted build".to_string();
                                        cx.notify();
                                    }))
                                    .child(app_icon("gift", 20.0)),
                            )
                            .child(
                                div()
                                    .id("composer-gif")
                                .tooltip({
                                    let label: String = "GIF".to_string();
                                    move |_window, cx| {
                                        let label = label.clone();
                                        cx.new(move |_| TooltipText(label)).into()
                                    }
                                })
                                    .px_1()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.status = "GIF search is not available in this self-hosted build".to_string();
                                        cx.notify();
                                    }))
                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).child("GIF")),
                            )
                            .child(
                                div()
                                    .id("composer-sticker")
                                .tooltip({
                                    let label: String = "Sticker".to_string();
                                    move |_window, cx| {
                                        let label = label.clone();
                                        cx.new(move |_| TooltipText(label)).into()
                                    }
                                })
                                    .px_1()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.status = "Stickers are not available in this self-hosted build".to_string();
                                        cx.notify();
                                    }))
                                    .child(app_icon("sticker", 20.0)),
                            )
                            .child(
                                div()
                                    .id("composer-emoji")
                                .tooltip({
                                    let label: String = "Emoji".to_string();
                                    move |_window, cx| {
                                        let label = label.clone();
                                        cx.new(move |_| TooltipText(label)).into()
                                    }
                                })
                                    .px_1()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        let input = screen.dm_composer.clone();
                                        input.update(cx, |input, _| {
                                            let current = input.content().to_string();
                                            input.set_content(&format!("{current}\u{1f600}"));
                                        });
                                        cx.notify();
                                    }))
                                    .child(app_icon("smile", 20.0)),
                            )
                                .child(
                                    div()
                                        .id("composer-apps")
                                    .tooltip({
                                        let label: String = "Apps".to_string();
                                        move |_window, cx| {
                                            let label = label.clone();
                                            cx.new(move |_| TooltipText(label)).into()
                                        }
                                    })
                                        .px_1()
                                        .py_1()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .text_color(rgba(crate::theme::TEXT_MUTED))
                                        .on_click(cx.listener(|screen, _, _, cx| {
                                            screen.status =
                                                "Apps are not available in this self-hosted build".to_string();
                                            cx.notify();
                                        }))
                                        .child(app_icon("grid", 20.0)),
                                )
                            )
                            ,
                    ),
            );

        let selected_channel_name = self
            .selected_channel_id
            .as_ref()
            .and_then(|id| self.channels.iter().find(|channel| &channel.id == id))
            .map(|channel| channel.name.clone());
        let selected_channel_topic = self
            .selected_channel_id
            .as_ref()
            .and_then(|id| self.channels.iter().find(|channel| &channel.id == id))
            .map(|channel| channel.topic.clone())
            .filter(|topic| !topic.is_empty());

        {
            let channel_label = selected_channel_name
                .as_ref()
                .map(|name| format!("#{name}"));
            let context_name = match self.mode {
                HomeMode::Servers => None,
                HomeMode::Direct => selected_direct_peer_name.clone(),
                HomeMode::Groups => selected_group_name.clone(),
            };
            let unread_total: i64 = self.unread_counts.values().sum();
            let title = window_title_text(
                self.mode,
                channel_label.as_deref(),
                selected_server_name_for_title.as_deref(),
                context_name.as_deref(),
                unread_total,
            );
            _window.set_window_title(&title);
        }

        div()
            .size_full()
            .relative()
            .flex()
            .flex_row()
            .bg(rgba(crate::theme::BG_APP))
            .text_color(rgba(crate::theme::TEXT))
            .on_key_down(cx.listener(|screen, event: &gpui::KeyDownEvent, window, cx| {
                let keystroke = &event.keystroke;
                if is_quick_switch_keystroke(
                    &keystroke.key,
                    keystroke.modifiers.control,
                    keystroke.modifiers.platform,
                ) {
                    screen.show_quick_switch = !screen.show_quick_switch;
                    if screen.show_quick_switch {
                        screen.quick_selected = 0;
                    }
                    cx.notify();
                } else if is_shortcuts_help_key(
                    &keystroke.key,
                    keystroke.modifiers.control,
                    keystroke.modifiers.platform,
                ) {
                    screen.show_shortcuts = !screen.show_shortcuts;
                    cx.notify();
                } else if keystroke.key.eq_ignore_ascii_case("escape")
                    && (screen.show_quick_switch
                        || screen.show_shortcuts
                        || screen.show_poll_form
                        || screen.show_pinned
                        || screen.show_inbox
                        || screen.show_server_tools
                        || screen.show_saved
                        || screen.profile_user.is_some()
                        || screen.show_emoji_picker
                        || screen.show_new_server
                        || screen.show_join
                        || screen.show_new_channel
                        || screen.show_new_category
                        || screen.show_new_thread
                        || screen.show_search
                        || screen.show_server_menu
                        || screen.show_plus_menu
                        || screen.forwarding_message.is_some())
                {
                    screen.show_quick_switch = false;
                    screen.show_shortcuts = false;
                    screen.show_poll_form = false;
                    screen.show_pinned = false;
                    screen.show_inbox = false;
                    screen.show_server_tools = false;
                    screen.show_saved = false;
                    screen.profile_user = None;
                    screen.show_emoji_picker = false;
                    screen.show_new_server = false;
                    screen.show_join = false;
                    screen.show_new_channel = false;
                    screen.show_new_category = false;
                    screen.show_new_thread = false;
                    screen.show_search = false;
                    screen.show_server_menu = false;
                    screen.show_plus_menu = false;
                    screen.new_channel_category_id = None;
                    screen.forwarding_message = None;
                    cx.notify();
                } else if screen.show_quick_switch
                    && (keystroke.key.eq_ignore_ascii_case("down")
                        || keystroke.key.eq_ignore_ascii_case("up"))
                {
                    let query = screen
                        .quick_query_input
                        .read_with(cx, |input, _| input.content().to_string());
                    let len = quick_targets(
                        &query,
                        &screen.channels,
                        &screen.direct_conversations,
                        &screen.groups,
                        &screen.servers,
                        screen.selected_server_id.as_deref().unwrap_or_default(),
                    )
                    .len();
                    let delta = if keystroke.key.eq_ignore_ascii_case("down") {
                        1
                    } else {
                        -1
                    };
                    screen.quick_selected =
                        quick_move_selection(screen.quick_selected, delta, len);
                    cx.notify();
                } else if screen.show_quick_switch
                    && keystroke.key.eq_ignore_ascii_case("enter")
                {
                    let query = screen
                        .quick_query_input
                        .read_with(cx, |input, _| input.content().to_string());
                    let targets = quick_targets(
                        &query,
                        &screen.channels,
                        &screen.direct_conversations,
                        &screen.groups,
                        &screen.servers,
                        screen.selected_server_id.as_deref().unwrap_or_default(),
                    );
                    if let Some(target) = targets
                        .get(
                            screen
                                .quick_selected
                                .min(targets.len().saturating_sub(1)),
                        )
                        .cloned()
                    {
                        screen.jump_to_quick_target(target, cx);
                    }
                } else if keystroke.key.eq_ignore_ascii_case("enter") {
                    let composer_entity = match screen.mode {
                        HomeMode::Servers => &screen.composer_input,
                        HomeMode::Direct => &screen.dm_composer,
                        HomeMode::Groups => &screen.group_composer,
                    };
                    let composer_focused = composer_entity
                        .read_with(cx, |input, cx| input.focus_handle(cx).is_focused(window));
                    let edit_focused = screen
                        .edit_input
                        .read_with(cx, |input, cx| input.focus_handle(cx).is_focused(window));
                    match enter_action(keystroke.modifiers.shift, composer_focused, edit_focused)
                    {
                        EnterAction::Send => match screen.mode {
                            HomeMode::Servers => screen.send_current_message(cx),
                            HomeMode::Direct => screen.send_direct_message(cx),
                            HomeMode::Groups => screen.send_current_group_message(cx),
                        },
                        EnterAction::SaveEdit => match screen.mode {
                            HomeMode::Servers => {
                                if screen.selected_server_encrypted() {
                                    screen.save_encrypted_edit(cx)
                                } else {
                                    screen.save_edit(cx)
                                }
                            }
                            HomeMode::Direct => screen.save_direct_edit(cx),
                            HomeMode::Groups => screen.save_group_edit(cx),
                        },
                        EnterAction::None => {}
                    }
                }
            }))
            .on_drop(cx.listener(|screen, paths: &gpui::ExternalPaths, _, cx| {
                if let Some(path) = dropped_attachment_path(paths.paths()) {
                    screen
                        .attach_path_input
                        .update(cx, |input, _| input.set_content(&path));
                    screen.status = format!("Attachment ready: {path}");
                    cx.notify();
                }
            }))
            .child(mode_column)
            .child(match self.mode {
                HomeMode::Direct => direct_layout,
                HomeMode::Groups => group_layout,
                HomeMode::Servers => div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .h_full()
                            .child(
                                div()
                                    .id("channel-column-scroll")
                                    .flex_1()
                                    .overflow_y_scroll()
                                    .child(channel_column),
                            )
                            .child(self.user_panel(cx)),
                    )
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
                                        .pt(gpui::px(5.0))
                                        .pb(gpui::px(5.0))
                                        .border_b_1()
                                        .border_color(rgba(0xffffff22))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(app_icon("hash", 18.0))
                                                        .child(
                                                            div()
                                                                .text_base()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .child(name.clone()),
                                                        ),
                                                )
                                                .child(if self.selected_server_encrypted() {
                                                    div()
                                                        .flex_none()
                                                        .child(app_icon("lock", 14.0))
                                                        .into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                })
                                                .child(if let Some(topic) = &selected_channel_topic {
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_3()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .w(gpui::px(1.0))
                                                                .h(gpui::px(20.0))
                                                                .bg(rgba(crate::theme::BORDER_STRONG)),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .text_sm()
                                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .child(topic.clone()),
                                                        )
                                                        .into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("toggle-channel-notifications")
                                            .tooltip({
                                                let label: String = if self.selected_channel_id.as_deref().is_some_and(|id| self.muted_channels.contains(id)) { "Unmute notifications".to_string() } else { "Notification settings".to_string() };
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_3()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(if self.selected_channel_id.as_deref().is_some_and(|id| self.muted_channels.contains(id)) {
                                                    rgba(crate::theme::ACCENT)
                                                } else {
                                                    rgba(crate::theme::BG_RAISED)
                                                })
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    if let Some(channel_id) = screen.selected_channel_id.clone() {
                                                        if screen.muted_channels.contains(&channel_id) {
                                                            screen.muted_channels.remove(&channel_id);
                                                            screen.status =
                                                                "Notifications enabled for this channel".to_string();
                                                        } else {
                                                            screen.muted_channels.insert(channel_id);
                                                            screen.status =
                                                                "Notifications muted for this channel".to_string();
                                                        }
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(app_icon("bell", 20.0)),
                                        )
                                        .child(
                                            div()
                                                .id("toggle-pinned")
                                                .tooltip({
                                                    let label: String = "Pins".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_3()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(crate::theme::BG_RAISED))
                                                .text_sm()
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.show_pinned =
                                                        !screen.show_pinned;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(app_icon("pin", 20.0))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .child(self.pinned_messages.len().to_string()),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("toggle-members")
                                                .tooltip({
                                                    let label: String = "Members".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                .px_3()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(if self.show_members {
                                                    rgba(crate::theme::ACCENT)
                                                } else {
                                                    rgba(crate::theme::BG_RAISED)
                                                })
                                                .text_sm()
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.show_members =
                                                        !screen.show_members;
                                                    cx.notify();
                                                }))
                                                .child(app_icon("users", 22.0)),
                                        )
                                                    .child(
                                                        div()
                                                            .id("new-thread-toggle")
                                                            .tooltip({
                                                                let label: String = "Create thread".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                            .px_3()
                                                            .py_1()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(if self.show_new_thread {
                                                                rgba(crate::theme::ACCENT)
                                                            } else {
                                                                rgba(crate::theme::BG_RAISED)
                                                            })
                                                            .text_sm()
                                                            .on_click(cx.listener(|screen, _, _, cx| {
                                                                screen.show_new_thread = !screen.show_new_thread;
                                                                if screen.show_new_thread {
                                                                    screen.show_new_channel = false;
                                                                    screen.show_new_category = false;
                                                                    screen.show_new_server = false;
                                                                    screen.show_join = false;
                                                                }
                                                                cx.notify();
                                                            }))
                                                            .child(app_icon("messages-square", 20.0)),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("header-search")
                                                            .w(gpui::px(200.0))
                                                            .flex_none()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_1()
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .bg(rgba(crate::theme::BG_INPUT))
                                                            .on_key_down(cx.listener(|screen, event: &gpui::KeyDownEvent, _, cx| {
                                                                if event.keystroke.key.eq_ignore_ascii_case("enter") {
                                                                    screen.run_search(cx);
                                                                }
                                                            }))
                                                            .child(div().flex_1().child(self.server_search_input.clone()))
                                                            .child(app_icon("search", 14.0)),
                                                    )
                                                        .child(
                                                            div()
                                                                .id("toggle-inbox")
                                                            .tooltip({
                                                                let label: String = "Inbox".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                                .px_3()
                                                                .py_1()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(if self.show_inbox {
                                                                    rgba(crate::theme::ACCENT)
                                                                } else {
                                                                    rgba(crate::theme::BG_RAISED)
                                                                })
                                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                                    screen.show_inbox = !screen.show_inbox;
                                                                    cx.notify();
                                                                }))
                                                                .child(app_icon("inbox", 20.0)),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("toggle-help")
                                                            .tooltip({
                                                                let label: String = "Help".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                                .px_3()
                                                                .py_1()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(if self.show_shortcuts {
                                                                    rgba(crate::theme::ACCENT)
                                                                } else {
                                                                    rgba(crate::theme::BG_RAISED)
                                                                })
                                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                                    screen.show_shortcuts = !screen.show_shortcuts;
                                                                    cx.notify();
                                                                }))
                                                                .child(app_icon("help", 20.0)),
                                                        )
                                )
                                .child(if !self.message_search_results.is_empty() {
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(self.search_row(cx))
                                        .child(self.search_results_list(cx))
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(if !self.history_exhausted
                                    && if self.selected_server_encrypted() {
                                        !self.encrypted_messages.is_empty()
                                    } else {
                                        !self.messages.is_empty()
                                    }
                                {
                                    self.older_messages_button(cx).into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(div().flex_1().pt_4().child(if self.selected_server_encrypted() {
                                    if self.encrypted_messages.is_empty() {
                                        div()
                                            .px_4()
                                            .py_3()
                                            .text_color(rgba(0xa6adc8ff))
                                            .child("No encrypted messages yet")
                                            .into_any_element()
                                    } else {
                                        uniform_list(
                                            "encrypted-messages",
                                            self.encrypted_messages.len(),
                                            cx.processor(|screen, range, _window, cx| {
                                                let mut items = Vec::new();
                                                let boundary_ix = screen.unread_boundary_ms.and_then(|boundary| {
                                                    let created: Vec<i64> = screen
                                                        .encrypted_messages
                                                        .iter()
                                                        .map(|message| message.created_at_ms)
                                                        .collect();
                                                    first_unread_render_index(&created, boundary)
                                                });
                                                for ix in range {
                                                    let Some(message): Option<
                                                        &discord_core::servers::EncryptedChannelMessageSummary,
                                                    > = screen.encrypted_messages.get(
                                                        screen.encrypted_messages.len() - 1 - ix,
                                                    )
                                                    else {
                                                        continue;
                                                    };
                                                    let author = if message.sender_user_id
                                                        == screen.current_user_id
                                                    {
                                                        "You".to_string()
                                                    } else {
                                                        message
                                                            .sender_user_id
                                                            .chars()
                                                            .take(8)
                                                            .collect()
                                                    };
                                                    let body = screen
                                                        .encrypted_plaintext
                                                        .get(&message.id)
                                                        .cloned()
                                                        .unwrap_or_else(|| {
                                                            "[encrypted message]".to_string()
                                                        });
                                                    if parse_encrypted_poll_vote(&body).is_some() {
                                                        items.push(
                                                            div().id(format!(
                                                                "poll-vote-{}",
                                                                message.id
                                                            )),
                                                        );
                                                        continue;
                                                    }
                                                                                                        let quote = screen.quote_element("channel", message.reply_to_id.as_deref(), cx);
                                                                                                        let chips = screen.reaction_row(
                                                        "channel",
                                                        &screen.selected_channel_id.clone().unwrap_or_default(),
                                                        &message.id.clone(),
                                                        &body.clone(),
                                                        cx,
                                                    );
                                                    let previous: Option<&discord_core::servers::EncryptedChannelMessageSummary> = if ix > 0 {
                                                        Some(&screen.encrypted_messages[screen.encrypted_messages.len() - ix])
                                                    } else {
                                                        None
                                                    };
                                                    let grouped = previous.is_some_and(|prev| {
                                                        should_group(
                                                            &prev.sender_user_id,
                                                            prev.created_at_ms,
                                                            &message.sender_user_id,
                                                            message.created_at_ms,
                                                            message.reply_to_id.is_some(),
                                                        )
                                                    });
                                                    let mut content = div().flex().flex_col().gap_1().flex_1();

                                                    if previous.is_none()
                                                        || previous.is_some_and(|prev| {
                                                            day_number(prev.created_at_ms) != day_number(message.created_at_ms)
                                                        })
                                                    {
                                                        content = content.child(day_header(message.created_at_ms, now_ms()));
                                                    }
                                                    if boundary_ix == Some(ix) {
                                                        content = content.child(unread_divider());
                                                    }
                                                    if !grouped {
                                                        content = content.child(author_line(
                                                            &message.sender_user_id,
                                                            author.clone(),
                                                            message.created_at_ms,
                                                            message.edited_at_ms,
                                                            screen.group_members.iter().find(|m| m.user_id == message.sender_user_id).and_then(|m| m.color),
));
                                                    }
                                                    let dbl_body = body.clone();
                                                    let render_body = dbl_body.clone();
                                                    let dbl_id = message.id.clone();
                                                    let is_poll = screen.polls_by_message.contains_key(&message.id);
                                                    let body_element: gpui::AnyElement = if let Some(poll) =
                                                        screen.polls_by_message.get(&message.id).cloned()
                                                    {
                                                        screen.poll_card(&poll, cx)
                                                    } else if message.sender_user_id == screen.current_user_id {
                                                        div()
                                                            .id(format!("body-{}", message.id))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(move |screen, event, _, cx| {
                                                                if let gpui::ClickEvent::Mouse(mouse) = event {
                                                                    if is_double_click_count(mouse.down.click_count) {
                                                                        screen.start_edit(dbl_id.clone(), dbl_body.clone(), cx);
                                                                    }
                                                                }
                                                            }))
                                                            .child(screen.message_body_element(&render_body, &message.id, cx))
                                                            .into_any_element()
                                                    } else {
                                                        screen.message_body_element(&body, &message.id, cx).into_any_element()
                                                    };
                                                    content = content.child(quote).child(body_element);
                                                    for file_id in &message.attachment_ids {
                                                        content = content.child(screen.attachment_element(file_id, screen.channel_mls_id.clone(), cx));
                                                    }
                                                    content = content.child(chips);
                                    if message.sender_user_id == screen.current_user_id && screen.is_hovered(&message.id) && !is_poll {
                                        if screen.editing_message_id.as_deref()
                                            == Some(message.id.as_str())
                                        {
                                            content = content.child(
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
                                                            .id("save-encrypted-edit")
                                                            .px_3()
                                                            .py_1()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0x5865f2ff))
                                                            .on_click(cx.listener(
                                                                |screen, _, _, cx| {
                                                                    screen.save_encrypted_edit(cx)
                                                                },
                                                            ))
                                                            .child("Save"),
                                                    ),
                                            );
                                        }
                                    }
                                                    let toolbar = if screen.is_hovered(&message.id) && !is_poll {
                                                        let t_id = message.id.clone();
                                                        let t_preview: String = body.clone();
                                                        let t_copy: String = body.clone();
                                                        let t_atts = message.attachment_ids.clone();
                                                        let t_source: Option<String> = screen.channel_mls_id.clone();
                                                        let t_context: String = screen.selected_channel_id.clone().unwrap_or_default();
                                                        let t_is_saved = screen.is_saved_message("channel", &t_context, &t_id);
                                                        let t_is_pinned = screen.pinned_messages.iter().any(|pin| pin.message_id == t_id);
                                                        let t_own = message.sender_user_id == screen.current_user_id;
                                                        let reply_id = t_id.clone();
                                                        let reply_preview = t_preview.clone();
                                                        let save_id = t_id.clone();
                                                        let save_context = t_context.clone();
                                                        let copy_text = t_copy.clone();
                                                        let fwd_body = t_copy.clone();
                                                        let fwd_atts = t_atts.clone();
                                                        let fwd_source = t_source.clone();
                                                        let pin_id = t_id.clone();
                                                        let pin_context = t_context.clone();
                                                        let thread_id = t_id.clone();
                                                        let thread_body = t_preview.clone();
                                                        let edit_id = t_id.clone();
                                                        let edit_body = t_preview.clone();
                                                        let delete_id = t_id.clone();
                                                        let mut toolbar = div()
                                                                .absolute()
                                                                .top(gpui::px(-14.0))
                                                                .right(gpui::px(16.0))
                                                                .flex()
                                                                .flex_row()
                                                                .gap_1()
                                                                .px_1()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .bg(rgba(crate::theme::BG_RAISED))
                                                                .border_1()
                                                                .border_color(rgba(crate::theme::BORDER))
                                                                                                                .child(
                                                            div()
                                                                .id(format!("toolbar-reply-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Reply".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.replying_to_id = Some(reply_id.clone());
                                                                    screen.replying_to_preview = reply_preview.clone();
                                                                    screen.status = format!("Replying to: {}", reply_preview);
                                                                    cx.notify();
                                                                }))
                                                                .child(app_icon("reply", 18.0)),
                                                        )

                                                        .child(
                                                            div()
                                                                .id(format!("toolbar-save-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = if t_is_saved { "Saved".to_string() } else { "Save".to_string() };
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.toggle_saved_message("channel".to_string(), save_context.clone(), save_id.clone(), cx);
                                                                }))
                                                                .child(app_icon("bookmark", 18.0)),
                                                        )

                                                        .child(
                                                            div()
                                                                .id(format!("toolbar-copy-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Copy".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.copy_message_text(copy_text.clone(), cx);
                                                                }))
                                                                .child(app_icon("copy", 18.0)),
                                                        )

                                                        .child(
                                                            div()
                                                                .id(format!("toolbar-forward-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Forward".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.begin_forwarding(
                                                                        ForwardingMessage {
                                                                            body: fwd_body.clone(),
                                                                            attachment_ids: fwd_atts.clone(),
                                                                            source_group_id: fwd_source.clone(),
                                                                        },
                                                                        cx,
                                                                    );
                                                                }))
                                                                .child(app_icon("forward", 18.0)),
                                                        )

                                                        .child(
                                                            div()
                                                                .id(format!("toolbar-thread-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Thread".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.create_thread_from_message(thread_id.clone(), thread_body.clone(), cx);
                                                                }))
                                                                .child(app_icon("messages-square", 20.0)),
                                                        );

                                                        if screen.can_manage_pins() {
                                                            toolbar = toolbar.child(
                                                                div()
                                                                    .id(format!("toolbar-pin-{}", message.id))
                                                                    .tooltip({
                                                                        let label: String = if t_is_pinned { "Unpin".to_string() } else { "Pin".to_string() };
                                                                        move |_window, cx| {
                                                                            let label = label.clone();
                                                                            cx.new(move |_| TooltipText(label)).into()
                                                                        }
                                                                    })
                                                                    .px_2()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .cursor_pointer()
                                                                    .bg(rgba(0xffffff14))
                                                                    .text_sm()
                                                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                                                        screen.pin_message_action(pin_id.clone(), "encrypted".to_string(), cx);
                                                                    }))
                                                                    .child(app_icon("pin", 20.0)),
                                                            );

                                                        }
                                                        if t_own {
                                                            toolbar = toolbar.child(
                                                                div()
                                                                    .id(format!("toolbar-edit-{}", message.id))
                                                                    .tooltip({
                                                                        let label: String = "Edit".to_string();
                                                                        move |_window, cx| {
                                                                            let label = label.clone();
                                                                            cx.new(move |_| TooltipText(label)).into()
                                                                        }
                                                                    })
                                                                    .px_2()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .cursor_pointer()
                                                                    .bg(rgba(0xffffff14))
                                                                    .text_sm()
                                                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                                                        screen.start_edit(edit_id.clone(), edit_body.clone(), cx);
                                                                    }))
                                                                    .child(app_icon("pencil", 18.0)),
                                                            );

                                                            toolbar = toolbar.child(
                                                                div()
                                                                    .id(format!("toolbar-delete-{}", message.id))
                                                                    .tooltip({
                                                                        let label: String = "Delete".to_string();
                                                                        move |_window, cx| {
                                                                            let label = label.clone();
                                                                            cx.new(move |_| TooltipText(label)).into()
                                                                        }
                                                                    })
                                                                    .px_2()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .cursor_pointer()
                                                                    .bg(rgba(0xffffff14))
                                                                    .text_sm()
                                                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                                                        screen.delete_encrypted_message_action(delete_id.clone(), cx);
                                                                    }))
                                                                    .child(app_icon("trash", 18.0)),
                                                            );

                                                        }
                                                        if !t_own && screen.can_manage_pins() {
                                                            toolbar = toolbar.child(
                                                                div()
                                                                    .id(format!("toolbar-delete-{}", message.id))
                                                                    .tooltip({
                                                                        let label: String = "Delete".to_string();
                                                                        move |_window, cx| {
                                                                            let label = label.clone();
                                                                            cx.new(move |_| TooltipText(label)).into()
                                                                        }
                                                                    })
                                                                    .px_2()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .cursor_pointer()
                                                                    .bg(rgba(0xffffff14))
                                                                    .text_sm()
                                                                    .on_click(cx.listener(move |screen, _, _, cx| {
                                                                        screen.delete_encrypted_message_action(t_id.clone(), cx);
                                                                    }))
                                                                    .child(app_icon("trash", 18.0)),
                                                            );
                                                        }
                                                        toolbar
                                                    } else {
                                                        div()
                                                    };
                                                    let hover_id = message.id.clone();
                                                    items.push(
                                                        div()
                                                            .px_4()
                                                            .py_1()
                                                            .when(grouped, |div| div.py_0p5())
                                                        .relative()
                                                            .w_full()
                                                            .bg(if screen.is_hovered(&message.id) {
                                                                rgba(0xffffff08)
                                                            } else {
                                                                rgba(0x00000000)
                                                            })
                                                            .when(ix == 0, |div| div.mt_5())
                                                            .id(format!("row-{}", hover_id))
                                                            .on_hover(cx.listener(move |screen, hovered, _, cx| {
                                                                if *hovered {
                                                                    screen.hovered_message = Some(hover_id.clone());
                                                                } else if screen.hovered_message.as_deref() == Some(hover_id.as_str()) {
                                                                    screen.hovered_message = None;
                                                                }
                                                                cx.notify();
                                                            }))
                                                            .flex()
                                                            .flex_row()
                                                            .gap_3()
                                                            .child(if grouped {
                                                                if screen.is_hovered(&message.id) {
                                                                    div()
                                                                        .w(gpui::px(40.0))
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                                                .child(format_time_ms(message.created_at_ms)),
                                                                        )
                                                                        .into_any_element()
                                                                } else {
                                                                    div().w(gpui::px(40.0)).into_any_element()
                                                                }
                                                            } else {
                                                                screen.avatar_element(&message.sender_user_id, &author)
                                                            })
                                                            .child(content)
                                                            .child(toolbar),
                                                    );
                                                }
                                                items
                                            }),
                                        ).track_scroll(&self.encrypted_messages_scroll)
                                        .h_full()
                                        .into_any_element()
                                    }
                                } else if self.messages.is_empty() {
                                    div()
                                        .px_4()
                                        .py_3()
                                        .text_color(rgba(0xa6adc8ff))
                                        .child("No messages yet")
                                        .into_any_element()
                                } else {
                                    uniform_list(
                                        "messages",
                                        self.messages.len(),
                                        cx.processor(|screen, range, _window, cx| {
                                            let mut items = Vec::new();
                                            let boundary_ix = screen.unread_boundary_ms.and_then(|boundary| {
                                                let created: Vec<i64> = screen
                                                    .messages
                                                    .iter()
                                                    .map(|message| message.created_at_ms)
                                                    .collect();
                                                first_unread_render_index(&created, boundary)
                                            });
                                            for ix in range {
                                                let Some(message): Option<&MessageSummary> = screen
                                                    .messages
                                                    .get(screen.messages.len() - 1 - ix)
                                                else {
                                                    continue;
                                                };
                                                let author_prefix: String =
                                                    message.author_id.chars().take(8).collect();
                                                let previous = if ix > 0 {
                                                    Some(&screen.messages[screen.messages.len() - ix])
                                                } else {
                                                    None
                                                };
                                                let grouped = previous.is_some_and(|prev| {
                                                    is_continuation(prev, message)
                                                });
                                                let author_label =
                                                    if let Some(webhook_name) = &message.webhook_name {
                                                        webhook_name.clone()
                                                    } else if message.author_id
                                                        == screen.current_user_id
                                                    {
                                                        "You".to_string()
                                                    } else {
                                                        author_prefix.clone()
                                                    };
                                                let mut item = div().flex().flex_col().gap_1().flex_1();

                                                if previous.is_none()
                                                    || previous.is_some_and(|prev| {
                                                        day_number(prev.created_at_ms) != day_number(message.created_at_ms)
                                                    })
                                                {
                                                    item = item.child(day_header(message.created_at_ms, now_ms()));
                                                }
                                                if boundary_ix == Some(ix) {
                                                    item = item.child(unread_divider());
                                                }
                                                if !grouped {
                                                    item = item.child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                div()
                                                                    .text_base()
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .text_color(match screen
                                                                        .server_members
                                                                        .iter()
                                                                        .find(|member| member.user_id == message.author_id)
                                                                        .and_then(|member| member.color)
                                                                    {
                                                                        Some(color) => rgba((color << 8) | 0xff),
                                                                        None => rgba(author_color(&message.author_id)),
                                                                    })
                                                                    .child(author_label.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(rgba(
                                                                        crate::theme::TEXT_MUTED,
                                                                    ))
                                                                    .id(format!("timestamp-{}", message.id))
                                                                    .tooltip({
                                                                        let full = format_datetime_ms(message.created_at_ms);
                                                                        move |_window, cx| {
                                                                            let full = full.clone();
                                                                            cx.new(move |_| TooltipText(full)).into()
                                                                        }
                                                                    })
                                                                    .child(format!(
                                                                        "{}{}",
                                                                        discord_timestamp_label(message.created_at_ms, now_ms()),
                                                                        edited_suffix(
                                                                            message.edited_at_ms
                                                                        ),
                                                                    )),
                                                            ),
                                                    );
                                                }
                                                let dbl_body = message.body.clone();
                                                let dbl_id = message.id.clone();
                                                let body_element: gpui::AnyElement = if let Some(poll) =
                                                    screen.polls_by_message.get(&message.id)
                                                {
                                                    screen.poll_card(poll, cx)
                                                } else if message.author_id == screen.current_user_id && screen.is_hovered(&message.id) {
                                                    div()
                                                        .id(format!("body-{}", message.id))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(move |screen, event, _, cx| {
                                                            if let gpui::ClickEvent::Mouse(mouse) = event {
                                                                if is_double_click_count(mouse.down.click_count) {
                                                                    screen.start_edit(dbl_id.clone(), dbl_body.clone(), cx);
                                                                }
                                                            }
                                                        }))
                                                        .child(screen.message_body_element(&message.body, &message.id, cx))
                                                        .into_any_element()
                                                } else {
                                                    div().child(screen.message_body_element(&message.body, &message.id, cx)).into_any_element()
                                                };
                                                item = item.child(body_element);
                                                let avatar = if grouped {
                                                    if screen.is_hovered(&message.id) {
                                                        div()
                                                            .w(gpui::px(40.0))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                                                    .child(format_time_ms(message.created_at_ms)),
                                                            )
                                                            .into_any_element()
                                                    } else {
                                                        div().w(gpui::px(40.0)).into_any_element()
                                                    }
                                                } else {
                                                    screen.avatar_element(&message.author_id, &author_label)
                                                };

                                                item = item.child(
                                                    screen.quote_element(
                                                        "channel",
                                                        message.reply_to_id.as_deref(),
                                                        cx,
                                                    ),
                                                );

                                                for file_id in &message.attachment_ids {
                                                    item = item.child(
                                                        screen.attachment_element(file_id, None, cx),
                                                    );
                                                }

                                                item = item.child(screen.reaction_row(
                                                    "channel",
                                                    &screen
                                                        .selected_channel_id
                                                        .clone()
                                                        .unwrap_or_default(),
                                                    &message.id.clone(),
                                                    &message.body.clone(),
                                                    cx,
                                                ));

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
                                                                div().flex_1().child(
                                                                    screen.edit_input.clone(),
                                                                ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("save-edit")
                                                                    .px_3()
                                                                    .py_1()
                                                                    .rounded_md()
                                                                    .cursor_pointer()
                                                                    .bg(rgba(0x5865f2ff))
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
                                                }
                                                let toolbar = if screen.is_hovered(&message.id) {
                                                    let t_id = message.id.clone();
                                                    let t_preview: String = message.body.clone();
                                                    let t_copy: String = message.body.clone();
                                                    let t_atts = message.attachment_ids.clone();
                                                    let t_source: Option<String> = None;
                                                    let t_context: String = screen.selected_channel_id.clone().unwrap_or_default();
                                                    let t_is_saved = screen.is_saved_message("channel", &t_context, &t_id);
                                                    let t_is_pinned = screen.pinned_messages.iter().any(|pin| pin.message_id == t_id);
                                                    let t_own = message.author_id == screen.current_user_id;
                                                    let reply_id = t_id.clone();
                                                    let reply_preview = t_preview.clone();
                                                    let save_id = t_id.clone();
                                                    let save_context = t_context.clone();
                                                    let copy_text = t_copy.clone();
                                                    let fwd_body = t_copy.clone();
                                                    let fwd_atts = t_atts.clone();
                                                    let fwd_source = t_source.clone();
                                                    let pin_id = t_id.clone();
                                                    let pin_context = t_context.clone();
                                                    let thread_id = t_id.clone();
                                                    let thread_body = t_preview.clone();
                                                    let edit_id = t_id.clone();
                                                    let edit_body = t_preview.clone();
                                                    let delete_id = t_id.clone();
                                                    let mut toolbar = div()
                                                            .absolute()
                                                            .top(gpui::px(-14.0))
                                                            .right(gpui::px(16.0))
                                                            .flex()
                                                            .flex_row()
                                                            .gap_1()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .bg(rgba(crate::theme::BG_RAISED))
                                                            .border_1()
                                                            .border_color(rgba(crate::theme::BORDER))
                                                                                                        .child(
                                                        div()
                                                            .id(format!("toolbar-reply-{}", message.id))
                                                            .tooltip({
                                                                let label: String = "Reply".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff14))
                                                            .text_sm()
                                                            .on_click(cx.listener(move |screen, _, _, cx| {
                                                                screen.replying_to_id = Some(reply_id.clone());
                                                                screen.replying_to_preview = reply_preview.clone();
                                                                screen.status = format!("Replying to: {}", reply_preview);
                                                                cx.notify();
                                                            }))
                                                            .child(app_icon("reply", 18.0)),
                                                    )

                                                    .child(
                                                        div()
                                                            .id(format!("toolbar-save-{}", message.id))
                                                            .tooltip({
                                                                let label: String = if t_is_saved { "Saved".to_string() } else { "Save".to_string() };
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff14))
                                                            .text_sm()
                                                            .on_click(cx.listener(move |screen, _, _, cx| {
                                                                screen.toggle_saved_message("channel".to_string(), save_context.clone(), save_id.clone(), cx);
                                                            }))
                                                            .child(app_icon("bookmark", 18.0)),
                                                    )

                                                    .child(
                                                        div()
                                                            .id(format!("toolbar-copy-{}", message.id))
                                                            .tooltip({
                                                                let label: String = "Copy".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff14))
                                                            .text_sm()
                                                            .on_click(cx.listener(move |screen, _, _, cx| {
                                                                screen.copy_message_text(copy_text.clone(), cx);
                                                            }))
                                                            .child(app_icon("copy", 18.0)),
                                                    )

                                                    .child(
                                                        div()
                                                            .id(format!("toolbar-forward-{}", message.id))
                                                            .tooltip({
                                                                let label: String = "Forward".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff14))
                                                            .text_sm()
                                                            .on_click(cx.listener(move |screen, _, _, cx| {
                                                                screen.begin_forwarding(
                                                                    ForwardingMessage {
                                                                        body: fwd_body.clone(),
                                                                        attachment_ids: fwd_atts.clone(),
                                                                        source_group_id: fwd_source.clone(),
                                                                    },
                                                                    cx,
                                                                );
                                                            }))
                                                            .child(app_icon("forward", 18.0)),
                                                    )

                                                    .child(
                                                        div()
                                                            .id(format!("toolbar-thread-{}", message.id))
                                                            .tooltip({
                                                                let label: String = "Thread".to_string();
                                                                move |_window, cx| {
                                                                    let label = label.clone();
                                                                    cx.new(move |_| TooltipText(label)).into()
                                                                }
                                                            })
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(rgba(0xffffff14))
                                                            .text_sm()
                                                            .on_click(cx.listener(move |screen, _, _, cx| {
                                                                screen.create_thread_from_message(thread_id.clone(), thread_body.clone(), cx);
                                                            }))
                                                            .child(app_icon("messages-square", 20.0)),
                                                    );

                                                    if screen.can_manage_pins() {
                                                        toolbar = toolbar.child(
                                                            div()
                                                                .id(format!("toolbar-pin-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = if t_is_pinned { "Unpin".to_string() } else { "Pin".to_string() };
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.pin_message_action(pin_id.clone(), "text".to_string(), cx);
                                                                }))
                                                                .child(app_icon("pin", 20.0)),
                                                        );

                                                    }
                                                    if t_own {
                                                        toolbar = toolbar.child(
                                                            div()
                                                                .id(format!("toolbar-edit-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Edit".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.start_edit(edit_id.clone(), edit_body.clone(), cx);
                                                                }))
                                                                .child(app_icon("pencil", 18.0)),
                                                        );

                                                        toolbar = toolbar.child(
                                                            div()
                                                                .id(format!("toolbar-delete-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Delete".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.delete_current_message(delete_id.clone(), cx);
                                                                }))
                                                                .child(app_icon("trash", 18.0)),
                                                        );

                                                    }
                                                    if !t_own && screen.can_manage_pins() {
                                                        toolbar = toolbar.child(
                                                            div()
                                                                .id(format!("toolbar-delete-{}", message.id))
                                                                .tooltip({
                                                                    let label: String = "Delete".to_string();
                                                                    move |_window, cx| {
                                                                        let label = label.clone();
                                                                        cx.new(move |_| TooltipText(label)).into()
                                                                    }
                                                                })
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(rgba(0xffffff14))
                                                                .text_sm()
                                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                                    screen.delete_current_message(t_id.clone(), cx);
                                                                }))
                                                                .child(app_icon("trash", 18.0)),
                                                        );
                                                    }
                                                    toolbar
                                                } else {
                                                    div()
                                                };
                                                let hover_id = message.id.clone();
                                                items.push(
                                                    div()
                                                        .px_4()
                                                        .py_1()
                                                        .when(grouped, |div| div.py_0p5())
                                                    .relative()
                                                        .w_full()
                                                        .bg(if screen.is_hovered(&message.id) {
                                                            rgba(0xffffff08)
                                                        } else {
                                                            rgba(0x00000000)
                                                        })
                                                        .when(ix == 0, |div| div.mt_5())
                                                        .id(format!("row-{}", hover_id))
                                                        .on_hover(cx.listener(move |screen, hovered, _, cx| {
                                                            if *hovered {
                                                                screen.hovered_message = Some(hover_id.clone());
                                                            } else if screen.hovered_message.as_deref() == Some(hover_id.as_str()) {
                                                                screen.hovered_message = None;
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .flex()
                                                        .flex_row()
                                                        .gap_3()
                                                        .child(avatar)
                                                        .child(item)
                                                        .child(toolbar),
                                                );
                                            }
                                            items
                                        }),
                                    ).track_scroll(&self.messages_scroll)
                                    .h_full()
                                    .into_any_element()
                                }))
                                .child(if self.show_emoji_picker {
                                    let mut emoji_row = div()
                                        .absolute()
                                        .bottom(gpui::px(76.0))
                                        .right(gpui::px(16.0))
                                        .w(gpui::px(320.0))
                                        .p_2()
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .flex_wrap()
                                        .rounded_lg()
                                        .bg(rgba(crate::theme::BG_FLOATING))
                                        .border_1()
                                        .border_color(rgba(crate::theme::BORDER));
                                    for (index, emoji) in [
                                        "😀", "😂", "😍", "🤔", "👍", "❤️", "🔥", "🎉", "👏", "🙏",
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    {
                                        emoji_row = emoji_row.child(
                                            div()
                                                .id(format!("emoji-{index}"))
                                                .px_2()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgba(crate::theme::BG_RAISED))
                                                .on_click(cx.listener(move |screen, _, _, cx| {
                                                    let input = screen.composer_input.clone();
                                                    input.update(cx, |input, _| {
                                                        let current = input.content().to_string();
                                                        input.set_content(&format!(
                                                            "{current}{emoji}"
                                                        ));
                                                    });
                                                    cx.notify();
                                                }))
                                                .child(emoji),
                                        );
                                    }
                                    emoji_row.into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(self.forward_picker(cx))
                                .child(
                                    if self.show_poll_form {
                                        self.poll_form(cx).into_any_element()
                                    } else {
                                        div().into_any_element()
                                    },
                                )
                                .child(if let Some(text) = self.typing_summary_line() {
                                    div()
                                        .w_full()
                                        .px_4()
                                        .py_1()
                                        .text_xs()
                                        .text_color(rgba(crate::theme::TEXT_MUTED))
                                        .child(text)
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(
                                    div()
                                        .w_full()
                                        .px_4()
                                        .py_3()
                                        .border_t_1()
                                        .bg(rgba(crate::theme::BG_PANEL))
                                        .border_color(rgba(0xffffff22))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(if self.show_attach_field {
                                            div()
                                                .pb_2()
                                                .child(labelled_field(
                                                    "Attach file path (optional)",
                                                    self.attach_path_input.clone(),
                                                ))
                                                .into_any_element()
                                        } else {
                                            div().into_any_element()
                                        })
                                        .child(
                                            div()
                                                .relative()
                                                .flex_1()
                                                .child(if self.show_plus_menu {
                                                    div()
                                                        .absolute()
                                                        .bottom(gpui::px(44.0))
                                                        .left(gpui::px(0.0))
                                                        .w(gpui::px(220.0))
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1()
                                                        .p_2()
                                                        .rounded_lg()
                                                        .bg(rgba(crate::theme::BG_PANEL))
                                                        .border_1()
                                                        .border_color(rgba(crate::theme::BORDER))
                                                        .child(
                                                            div()
                                                                .id("plus-menu-attach")
                                                                .px_3()
                                                                .py_2()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                                    screen.show_attach_field = !screen.show_attach_field;
                                                                    screen.show_plus_menu = false;
                                                                    cx.notify();
                                                                }))
                                                                .child("Attach a file"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("plus-menu-poll")
                                                                .px_3()
                                                                .py_2()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                                    screen.show_poll_form = !screen.show_poll_form;
                                                                    screen.show_plus_menu = false;
                                                                    cx.notify();
                                                                }))
                                                                .child("Poll"),
                                                        )
                                                        .into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                })
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .rounded_lg()
                                                .w_full()
                                                .bg(rgba(crate::theme::BG_COMPOSER))
                                                .px_2()
                                                .py_2()
                                            .child(
                                                div()
                                                    .id("composer-attach")
                                                    .w(gpui::px(28.0))
                                                    .h(gpui::px(28.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                                    .on_click(cx.listener(|screen, _, _, cx| {{
                                                        screen.show_plus_menu = !screen.show_plus_menu;
                                                        cx.notify();
                                                    }}))
                                                    .child("+"),
                                            )
                                        .child(div().flex_1().child(self.composer_input.clone()))
                                        .child(
                                            div()
                                                .id("composer-gift")
                                            .tooltip({
                                                let label: String = "Gift a subscription".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.status = "Gifts are not available in this self-hosted build".to_string();
                                                    cx.notify();
                                                }))
                                                .child(app_icon("gift", 20.0)),
                                        )
                                        .child(
                                            div()
                                                .id("composer-gif")
                                            .tooltip({
                                                let label: String = "GIF".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.status = "GIF search is not available in this self-hosted build".to_string();
                                                    cx.notify();
                                                }))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).child("GIF")),
                                        )
                                        .child(
                                            div()
                                                .id("composer-sticker")
                                            .tooltip({
                                                let label: String = "Sticker".to_string();
                                                move |_window, cx| {
                                                    let label = label.clone();
                                                    cx.new(move |_| TooltipText(label)).into()
                                                }
                                            })
                                                .px_1()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_color(rgba(crate::theme::TEXT_MUTED))
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.status = "Stickers are not available in this self-hosted build".to_string();
                                                    cx.notify();
                                                }))
                                                .child(app_icon("sticker", 20.0)),
                                        )
                                        .child(
                                            div()
                                                .id("toggle-emoji-picker")
                                                .px_2()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .on_click(cx.listener(|screen, _, _, cx| {
                                                    screen.show_emoji_picker =
                                                        !screen.show_emoji_picker;
                                                    cx.notify();
                                                }))
                                                .child(app_icon("smile", 20.0)),
                                        )
                                            .child(
                                                div()
                                                    .id("composer-apps")
                                                .tooltip({
                                                    let label: String = "Apps".to_string();
                                                    move |_window, cx| {
                                                        let label = label.clone();
                                                        cx.new(move |_| TooltipText(label)).into()
                                                    }
                                                })
                                                    .px_1()
                                                    .py_1()
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .text_color(rgba(crate::theme::TEXT_MUTED))
                                                    .on_click(cx.listener(|screen, _, _, cx| {
                                                        screen.status =
                                                            "Apps are not available in this self-hosted build".to_string();
                                                        cx.notify();
                                                    }))
                                                    .child(app_icon("grid", 20.0)),
                                            )
                                        )
                                        )
                                        ,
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
                            .child(div().text_color(rgba(0xa6adc8ff)).child("Select a channel"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgba(0xa6adc8ff))
                                    .child(self.status.clone()),
                            ),
                    })
                    .child(if self.show_members {
                        self.members_panel(cx).into_any_element()
                    } else {
                        div().into_any_element()
                    }),
            })
            .child(
                if self.show_quick_switch {
                    div()
                        .absolute()
                        .top(gpui::px(72.0))
                        .left(gpui::px(360.0))
                        .child(self.quick_switch_panel(cx))
                        .into_any_element()
                } else {
                    div().into_any_element()
                },
            )
            .child(
                if self.show_shortcuts {
                    div()
                        .absolute()
                        .top(gpui::px(72.0))
                        .left(gpui::px(360.0))
                        .child(self.shortcuts_panel())
                        .into_any_element()
                } else {
                    div().into_any_element()
                },
            )
            .child(if self.show_server_tools {
                self.server_tools_overlay(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.show_saved {
                self.saved_panel(cx)
            } else {
                div().into_any_element()
            })
            .child(if self.show_pinned {
                self.pinned_panel(cx)
            } else {
                div().into_any_element()
            })
            .child(if self.show_inbox {
                self.inbox_panel(cx)
            } else {
                div().into_any_element()
            })
            .child(if self.profile_user.is_some() {
                self.profile_panel(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.mode == HomeMode::Direct && self.show_friends {
                self.friends_page(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.mode == HomeMode::Direct && self.show_nitro {
                self.dm_placeholder_page(
                    "Nitro",
                    "gem",
                    "Discord Nitro is not available in this self-hosted build.",
                )
                .into_any_element()
            } else if self.mode == HomeMode::Direct && self.show_shop {
                self.dm_placeholder_page(
                    "Shop",
                    "shopping-bag",
                    "The Shop is not available in this self-hosted build.",
                )
                .into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.show_server_menu {
                self.server_menu_panel(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.show_new_server || self.show_join {
                self.server_creation_modal(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.show_new_channel {
                self.new_channel_modal(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.show_new_category {
                self.new_category_modal(cx).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(if self.show_new_thread {
                self.new_thread_modal(cx).into_any_element()
            } else {
                div().into_any_element()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        active_typing_ids, append_older_page, attachment_download_name, attachment_too_large,
        auto_load_fires, build_encrypted_polls, category_move_label, channel_in_collapsed_category,
        day_header_label, day_number, decode_image, dropped_attachment_path, edited_suffix,
        encrypted_poll_create_payload, encrypted_poll_vote_payload, enter_action,
        first_unread_render_index, format_datetime_ms, format_time_ms, format_typing_summary,
        forward_targets, group_reactions, guess_content_type, is_continuation,
        is_double_click_count, is_quick_switch_keystroke, is_shortcuts_help_key,
        media_toggle_action, member_to_user_summary, newest_scroll_target, oldest_created_ms,
        parse_encrypted_poll_create, parse_encrypted_poll_vote, parse_inline_markup,
        poll_has_ended, quick_move_selection, quick_targets, reply_jump_index,
        screen_share_next_join_status, server_unread_totals, should_auto_rejoin_voice,
        sort_members_by_role, switch_draft, thread_title_from_body, tile_is_speaking,
        token_expiry_ms, token_refresh_due, typing_due, unique_download_path, unread_badge_suffix,
        unread_total_for_kind, video_frames_changed, voice_count_suffix, window_title_text,
        EnterAction, ForwardTarget, ForwardTargetKind, HomeMode, HomeScreen, InlineKind,
        MediaToggleAction, QuickTarget, QuickTargetKind, MAX_ATTACHMENT_BYTES,
    };

    #[test]
    fn forward_targets_combine_directs_groups_and_channels() {
        let directs = vec![discord_core::conversations::DirectConversationListItem {
            conversation_id: "c1".to_string(),
            peer_user_id: "u1".to_string(),
            peer_username: "marie".to_string(),
            peer_display_name: "Marie Dupont".to_string(),
        }];
        let groups = vec![discord_core::groups::GroupSummary {
            id: "g1".to_string(),
            name: "Équipe projet".to_string(),
            created_by: "u1".to_string(),
            participant_count: 3,
        }];
        let channel = |id: &str, name: &str, kind: &str| discord_core::servers::ChannelSummary {
            id: id.to_string(),
            server_id: "srv1".to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
            position: 0,
            category_id: None,
            is_private: false,
            parent_id: None,
            thread_root_message_id: None,
            topic: String::new(),
            slowmode_seconds: 0,
            locked: false,
        };
        let channels = vec![
            channel("chan1", "général", "text"),
            channel("chan2", "vocal", "voice"),
            channel("chan3", "forum-fr", "forum"),
        ];
        let mut secret_channel = channel("chan9", "secret", "text");
        secret_channel.server_id = "srv2".to_string();
        let entries = vec![
            (
                "srv1".to_string(),
                "Communauté du samedi".to_string(),
                false,
                channels,
            ),
            (
                "srv2".to_string(),
                "Secret club".to_string(),
                true,
                vec![secret_channel],
            ),
        ];
        let targets = forward_targets(&directs, &groups, &entries);
        assert_eq!(targets.len(), 4);
        assert_eq!(targets[0].kind, ForwardTargetKind::Direct);
        assert_eq!(targets[0].label, "Marie Dupont");
        assert_eq!(targets[0].server_id, None);
        assert_eq!(targets[1].kind, ForwardTargetKind::Group);
        assert_eq!(targets[1].label, "Équipe projet");
        assert_eq!(targets[2].kind, ForwardTargetKind::Channel);
        assert_eq!(targets[2].id, "chan1");
        assert_eq!(targets[2].label, "Communauté du samedi #général");
        assert_eq!(targets[2].server_id.as_deref(), Some("srv1"));
        assert!(!targets[2].encrypted);
        assert_eq!(targets[3].id, "chan9");
        assert_eq!(targets[3].label, "Secret club #secret");
        assert_eq!(targets[3].server_id.as_deref(), Some("srv2"));
        assert!(targets[3].encrypted);
        assert!(forward_targets(&[], &[], &[]).is_empty());
    }

    #[test]
    fn first_unread_render_index_rules() {
        // Storage is newest-first; render order is oldest-first.
        let created = vec![300, 200, 100];
        assert_eq!(first_unread_render_index(&created, 150), Some(1));
        assert_eq!(first_unread_render_index(&created, 0), Some(0));
        assert_eq!(first_unread_render_index(&created, 250), Some(2));
        assert_eq!(first_unread_render_index(&created, 300), None);
        assert_eq!(first_unread_render_index(&created, 999), None);
        assert_eq!(first_unread_render_index(&[], 0), None);
    }

    #[test]
    fn unread_total_for_kind_rules() {
        let mut counts = std::collections::HashMap::new();
        counts.insert("direct:c1".to_string(), 3);
        counts.insert("direct:c2".to_string(), 2);
        counts.insert("group:g1".to_string(), 5);
        counts.insert("channel:ch1".to_string(), 7);
        assert_eq!(unread_total_for_kind(&counts, "direct"), 5);
        assert_eq!(unread_total_for_kind(&counts, "group"), 5);
        assert_eq!(unread_total_for_kind(&counts, "channel"), 7);
        assert_eq!(unread_total_for_kind(&counts, "missing"), 0);
        assert_eq!(
            unread_total_for_kind(&std::collections::HashMap::new(), "direct"),
            0
        );
    }

    #[test]
    fn quick_move_selection_rules() {
        assert_eq!(quick_move_selection(0, 1, 3), 1);
        assert_eq!(quick_move_selection(2, 1, 3), 2);
        assert_eq!(quick_move_selection(0, -1, 3), 0);
        assert_eq!(quick_move_selection(2, -1, 3), 1);
        assert_eq!(quick_move_selection(5, 1, 0), 0);
        assert_eq!(quick_move_selection(9, 1, 3), 2);
    }

    #[test]
    fn collapsed_category_rules() {
        let collapsed: std::collections::HashSet<String> =
            ["cat1".to_string()].into_iter().collect();
        assert!(channel_in_collapsed_category(Some("cat1"), &collapsed));
        assert!(!channel_in_collapsed_category(Some("cat2"), &collapsed));
        assert!(!channel_in_collapsed_category(None, &collapsed));
        assert!(!channel_in_collapsed_category(
            Some("cat1"),
            &std::collections::HashSet::new()
        ));
    }

    #[test]
    fn window_title_rules() {
        assert_eq!(
            window_title_text(
                HomeMode::Servers,
                Some("#général"),
                Some("Communauté du samedi"),
                None,
                0
            ),
            "#général — Communauté du samedi"
        );
        assert_eq!(
            window_title_text(HomeMode::Servers, Some("#général"), None, None, 0),
            "#général"
        );
        assert_eq!(
            window_title_text(HomeMode::Direct, None, None, Some("Marie Dupont"), 0),
            "Marie Dupont"
        );
        assert_eq!(
            window_title_text(HomeMode::Groups, None, None, Some("Équipe projet"), 0),
            "Équipe projet"
        );
        assert_eq!(
            window_title_text(HomeMode::Servers, None, None, None, 0),
            "Discord"
        );
        assert_eq!(
            window_title_text(HomeMode::Direct, None, None, None, 0),
            "Discord"
        );
        assert_eq!(
            window_title_text(
                HomeMode::Servers,
                Some("#général"),
                Some("Serveur"),
                None,
                7
            ),
            "(7) #général — Serveur"
        );
        assert_eq!(
            window_title_text(HomeMode::Direct, None, None, Some("Marie"), 2),
            "(2) Marie"
        );
    }

    #[test]
    fn inline_markup_spoiler_rules() {
        assert_eq!(
            parse_inline_markup("avant ||secret|| apres"),
            vec![
                (InlineKind::Plain, "avant ".to_string()),
                (InlineKind::Spoiler, "secret".to_string()),
                (InlineKind::Plain, " apres".to_string()),
            ]
        );
        assert_eq!(
            parse_inline_markup("||unclosed"),
            vec![(InlineKind::Plain, "||unclosed".to_string())]
        );
        assert_eq!(
            parse_inline_markup("a **b ||c|| d** e"),
            vec![
                (InlineKind::Plain, "a ".to_string()),
                (InlineKind::Bold, "b ||c|| d".to_string()),
                (InlineKind::Plain, " e".to_string()),
            ]
        );
    }

    #[test]
    fn inline_markup_underline_mention_rules() {
        assert_eq!(
            parse_inline_markup("a __underlined__ b"),
            vec![
                (InlineKind::Plain, "a ".to_string()),
                (InlineKind::Underline, "underlined".to_string()),
                (InlineKind::Plain, " b".to_string()),
            ]
        );
        assert_eq!(
            parse_inline_markup("salut @marie.dupont !"),
            vec![
                (InlineKind::Plain, "salut ".to_string()),
                (InlineKind::Mention, "@marie.dupont".to_string()),
                (InlineKind::Plain, " !".to_string()),
            ]
        );
        // An @ inside a word (email) is not a mention.
        assert_eq!(
            parse_inline_markup("mail a@b.com"),
            vec![(InlineKind::Plain, "mail a@b.com".to_string())]
        );
    }

    #[test]
    fn inline_markup_parsing_rules() {
        assert_eq!(
            parse_inline_markup("plain text"),
            vec![(InlineKind::Plain, "plain text".to_string())]
        );
        assert_eq!(
            parse_inline_markup("a **bold** b"),
            vec![
                (InlineKind::Plain, "a ".to_string()),
                (InlineKind::Bold, "bold".to_string()),
                (InlineKind::Plain, " b".to_string()),
            ]
        );
        assert_eq!(
            parse_inline_markup("a *italic* b"),
            vec![
                (InlineKind::Plain, "a ".to_string()),
                (InlineKind::Italic, "italic".to_string()),
                (InlineKind::Plain, " b".to_string()),
            ]
        );
        assert_eq!(
            parse_inline_markup("run `cargo test` now"),
            vec![
                (InlineKind::Plain, "run ".to_string()),
                (InlineKind::Code, "cargo test".to_string()),
                (InlineKind::Plain, " now".to_string()),
            ]
        );
        assert_eq!(
            parse_inline_markup("**unclosed"),
            vec![(InlineKind::Plain, "**unclosed".to_string())]
        );
        assert_eq!(
            parse_inline_markup("see https://example.com/x."),
            vec![
                (InlineKind::Plain, "see ".to_string()),
                (InlineKind::Link, "https://example.com/x".to_string()),
                (InlineKind::Plain, ".".to_string()),
            ]
        );
    }

    #[test]
    fn voice_count_suffix_rules() {
        assert_eq!(voice_count_suffix(0), "");
        assert_eq!(voice_count_suffix(1), "1");
        assert_eq!(voice_count_suffix(12), "12");
    }

    #[test]
    fn dropped_attachment_path_rules() {
        assert_eq!(dropped_attachment_path(&[]), None);
        assert_eq!(
            dropped_attachment_path(&[std::path::PathBuf::from("/tmp/photo.png")]).as_deref(),
            Some("/tmp/photo.png")
        );
        assert_eq!(
            dropped_attachment_path(&[
                std::path::PathBuf::from("/tmp/a.txt"),
                std::path::PathBuf::from("/tmp/b.txt"),
            ])
            .as_deref(),
            Some("/tmp/a.txt")
        );
    }

    #[test]
    fn enter_action_rules() {
        assert_eq!(enter_action(false, true, false), EnterAction::Send);
        assert_eq!(enter_action(false, false, true), EnterAction::SaveEdit);
        assert_eq!(enter_action(false, true, true), EnterAction::SaveEdit);
        assert_eq!(enter_action(false, false, false), EnterAction::None);
        assert_eq!(enter_action(true, true, false), EnterAction::None);
        assert_eq!(enter_action(true, false, true), EnterAction::None);
    }

    #[test]
    fn encrypted_poll_payloads_round_trip() {
        let payload = encrypted_poll_create_payload(
            "  On valide ?  ",
            &[" Oui ".to_string(), "Non".to_string()],
            None,
        )
        .unwrap();
        let (question, options, expires) = parse_encrypted_poll_create(&payload).unwrap();
        assert_eq!(question, "On valide ?");
        assert_eq!(options, vec!["Oui".to_string(), "Non".to_string()]);
        assert_eq!(expires, None);

        let expiring = encrypted_poll_create_payload(
            "Q?",
            &["Oui".to_string(), "Non".to_string()],
            Some(1_700_000_000_000),
        )
        .unwrap();
        assert_eq!(
            parse_encrypted_poll_create(&expiring).unwrap().2,
            Some(1_700_000_000_000)
        );

        let vote = encrypted_poll_vote_payload("msg1", 1);
        assert_eq!(
            parse_encrypted_poll_vote(&vote),
            Some(("msg1".to_string(), 1))
        );
        assert_eq!(parse_encrypted_poll_vote(&payload), None);
        assert_eq!(parse_encrypted_poll_create("hello"), None);
        assert_eq!(parse_encrypted_poll_create(&vote), None);
    }

    #[test]
    fn encrypted_poll_payloads_validate_like_plaintext_polls() {
        assert!(
            encrypted_poll_create_payload("", &["Oui".to_string(), "Non".to_string()], None)
                .is_none()
        );
        assert!(encrypted_poll_create_payload("Q?", &["Oui".to_string()], None).is_none());
        assert!(encrypted_poll_create_payload(
            "Q?",
            &[
                "a".to_string(),
                "b".to_string(),
                "c".to_string(),
                "d".to_string(),
                "e".to_string()
            ],
            None,
        )
        .is_none());
        assert!(encrypted_poll_create_payload(
            "Q?",
            &["Oui".to_string(), " oui ".to_string()],
            None
        )
        .is_none());
        assert!(
            encrypted_poll_create_payload("Q?", &["Oui".to_string(), " ".to_string()], None)
                .is_none()
        );
    }

    #[test]
    fn encrypted_polls_aggregate_the_latest_vote_per_sender() {
        let message = |id: &str, sender: &str, created: i64| {
            discord_core::servers::EncryptedChannelMessageSummary {
                id: id.to_string(),
                channel_id: "chan1".to_string(),
                sender_user_id: sender.to_string(),
                ciphertext_b64: String::new(),
                created_at_ms: created,
                attachment_ids: Vec::new(),
                reply_to_id: None,
                edited_at_ms: None,
            }
        };
        let create = encrypted_poll_create_payload(
            "On valide ?",
            &["Oui".to_string(), "Non".to_string()],
            None,
        )
        .unwrap();
        let mut plaintext = std::collections::HashMap::new();
        plaintext.insert("m1".to_string(), create);
        plaintext.insert("m2".to_string(), encrypted_poll_vote_payload("m1", 1));
        plaintext.insert("m3".to_string(), encrypted_poll_vote_payload("m1", 0));
        plaintext.insert("m4".to_string(), encrypted_poll_vote_payload("m1", 1));
        plaintext.insert("m5".to_string(), encrypted_poll_vote_payload("ghost", 0));
        plaintext.insert("m6".to_string(), encrypted_poll_vote_payload("m1", 9));
        plaintext.insert("m7".to_string(), "ordinary chatter".to_string());
        let messages = vec![
            message("m7", "bob", 700),
            message("m6", "bob", 600),
            message("m5", "carol", 500),
            message("m4", "alice", 400),
            message("m3", "alice", 300),
            message("m2", "bob", 200),
            message("m1", "alice", 100),
        ];
        let polls = build_encrypted_polls(&messages, &plaintext, "bob");
        let poll = polls.get("m1").expect("poll rebuilt from payload");
        assert_eq!(poll.question, "On valide ?");
        assert_eq!(poll.created_by, "alice");
        assert_eq!(poll.options.len(), 2);
        assert_eq!(poll.options[0].label, "Oui");
        assert_eq!(poll.options[0].votes, 0);
        assert_eq!(poll.options[1].votes, 2);
        assert_eq!(poll.total_votes, 2);
        assert_eq!(poll.user_vote_option_id.as_deref(), Some("1"));
    }

    #[test]
    fn drafts_survive_context_switches() {
        let mut drafts: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        // Type in chan1, switch to chan2: nothing there yet.
        let restored = switch_draft(&mut drafts, Some("channel:1"), "hello", Some("channel:2"));
        assert_eq!(restored, "");
        // Switch back: the draft is still there.
        let restored = switch_draft(&mut drafts, Some("channel:2"), "", Some("channel:1"));
        assert_eq!(restored, "hello");
        // Clearing the composer clears the draft for good.
        let restored = switch_draft(&mut drafts, Some("channel:1"), "", Some("channel:2"));
        assert_eq!(restored, "");
        let restored = switch_draft(&mut drafts, Some("channel:2"), "", Some("channel:1"));
        assert_eq!(restored, "");
        // No previous context (first selection) just restores.
        drafts.insert("direct:9".to_string(), "hey".to_string());
        let restored = switch_draft(&mut drafts, None, "", Some("direct:9"));
        assert_eq!(restored, "hey");
    }

    #[test]
    fn unread_badge_suffix_rules() {
        assert_eq!(unread_badge_suffix(0), "");
        assert_eq!(unread_badge_suffix(-3), "");
        assert_eq!(unread_badge_suffix(1), " (1)");
        assert_eq!(unread_badge_suffix(42), " (42)");
    }

    #[test]
    fn poll_ended_rules() {
        assert!(!poll_has_ended(None, 1_700_000_000_000));
        assert!(!poll_has_ended(Some(1_700_000_000_001), 1_700_000_000_000));
        assert!(poll_has_ended(Some(1_700_000_000_000), 1_700_000_000_000));
        assert!(poll_has_ended(Some(1_699_999_999_999), 1_700_000_000_000));
    }

    #[test]
    fn auto_rejoin_voice_rules() {
        // Session dropped while still viewing the joined voice channel.
        assert!(should_auto_rejoin_voice(
            Some("voice1"),
            Some("voice1"),
            false
        ));
        // Still connected: nothing to do.
        assert!(!should_auto_rejoin_voice(
            Some("voice1"),
            Some("voice1"),
            true
        ));
        // User moved to another channel: do not drag them back.
        assert!(!should_auto_rejoin_voice(
            Some("voice1"),
            Some("text1"),
            false
        ));
        // Not in a voice channel at all.
        assert!(!should_auto_rejoin_voice(None, Some("text1"), false));
        assert!(!should_auto_rejoin_voice(Some("voice1"), None, false));
    }

    #[test]
    fn video_frame_change_rules() {
        let mut previous: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        let mut current: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        assert!(!video_frames_changed(&previous, &current));
        current.insert("local".to_string(), 100);
        assert!(video_frames_changed(&previous, &current));
        previous = current.clone();
        assert!(!video_frames_changed(&previous, &current));
        current.insert("local".to_string(), 200);
        assert!(video_frames_changed(&previous, &current));
        current.remove("local");
        assert!(video_frames_changed(&previous, &current));
    }

    #[test]
    fn screen_share_status_rules() {
        assert_eq!(
            screen_share_next_join_status(true),
            "Screen share applies on next join"
        );
        assert_eq!(
            screen_share_next_join_status(false),
            "Screen sharing is not included in this build"
        );
    }

    #[test]
    fn member_to_user_summary_carries_identity_fields() {
        let member = discord_core::servers::MemberSummary {
            color: None,
            user_id: "u42".to_string(),
            username: "marie".to_string(),
            display_name: "Marie Dupont".to_string(),
            role: "admin".to_string(),
            status_text: "En reunion".to_string(),
            avatar_file_id: Some("file7".to_string()),
            timeout_until_ms: None,
        };
        let user = member_to_user_summary(&member);
        assert_eq!(user.id, "u42");
        assert_eq!(user.username, "marie");
        assert_eq!(user.display_name, "Marie Dupont");
        assert_eq!(user.avatar_file_id.as_deref(), Some("file7"));
        assert!(user.email.is_empty());
    }

    #[test]
    fn day_header_rules() {
        let nov14 = 1_700_000_000_000;
        assert_eq!(day_number(0), 0);
        assert_eq!(day_number(86_399_999), 0);
        assert_eq!(day_number(86_400_000), 1);
        assert_eq!(day_header_label(nov14, nov14), "Today");
        assert_eq!(day_header_label(nov14 - 86_400_000, nov14), "Yesterday");
        assert_eq!(
            day_header_label(nov14 - 2 * 86_400_000, nov14),
            "2023-11-12"
        );
        assert_eq!(day_header_label(0, nov14), "1970-01-01");
    }

    #[test]
    fn attachment_size_limit_rules() {
        assert_eq!(MAX_ATTACHMENT_BYTES, 100 * 1024 * 1024);
        assert!(!attachment_too_large(0));
        assert!(!attachment_too_large(MAX_ATTACHMENT_BYTES));
        assert!(attachment_too_large(MAX_ATTACHMENT_BYTES + 1));
    }

    #[test]
    fn shortcuts_help_key_rules() {
        assert!(is_shortcuts_help_key("?", false, false));
        assert!(!is_shortcuts_help_key("?", true, false));
        assert!(!is_shortcuts_help_key("?", false, true));
        assert!(!is_shortcuts_help_key("k", false, false));
    }

    #[test]
    fn quick_switch_rules() {
        assert!(is_quick_switch_keystroke("k", true, false));
        assert!(is_quick_switch_keystroke("K", false, true));
        assert!(!is_quick_switch_keystroke("k", false, false));
        assert!(!is_quick_switch_keystroke("j", true, false));

        let channel = |id: &str, name: &str, kind: &str| discord_core::servers::ChannelSummary {
            id: id.to_string(),
            server_id: "srv1".to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
            position: 0,
            category_id: None,
            is_private: false,
            parent_id: None,
            thread_root_message_id: None,
            topic: String::new(),
            slowmode_seconds: 0,
            locked: false,
        };
        let channels = vec![
            channel("c1", "général", "text"),
            channel("c2", "vocal", "voice"),
        ];
        let directs = vec![discord_core::conversations::DirectConversationListItem {
            conversation_id: "d1".to_string(),
            peer_user_id: "u1".to_string(),
            peer_username: "marie".to_string(),
            peer_display_name: "Marie Dupont".to_string(),
        }];
        let groups = vec![discord_core::groups::GroupSummary {
            id: "g1".to_string(),
            name: "Équipe projet".to_string(),
            created_by: "u1".to_string(),
            participant_count: 3,
        }];

        let servers = vec![discord_core::servers::ServerSummary {
            id: "srv1".to_string(),
            name: "Communauté du samedi".to_string(),
            encryption_mode: "unencrypted".to_string(),
            owner_id: "u1".to_string(),
            role: "owner".to_string(),
            icon_file_id: None,
        }];
        let all = quick_targets("", &channels, &directs, &groups, &servers, "srv1");
        assert_eq!(all.len(), 5);
        assert_eq!(all[4].kind, QuickTargetKind::Server);
        assert_eq!(all[4].label, "Communauté du samedi");
        assert_eq!(all[0].kind, QuickTargetKind::Channel);
        assert_eq!(all[0].label, "#général");
        assert_eq!(all[0].server_id.as_deref(), Some("srv1"));

        let filtered = quick_targets("MARIE", &channels, &directs, &groups, &servers, "srv1");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].kind, QuickTargetKind::Direct);

        let by_name = quick_targets("équipe", &channels, &directs, &groups, &servers, "srv1");
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].kind, QuickTargetKind::Group);
    }

    #[test]
    fn category_move_label_rules() {
        assert_eq!(category_move_label(Some("Annonces")), "Move to Annonces");
        assert_eq!(category_move_label(None), "Move to no category");
    }

    #[test]
    fn datetime_formatting_rules() {
        assert_eq!(format_datetime_ms(0), "1970-01-01 00:00");
        assert_eq!(format_datetime_ms(3_723_000), "1970-01-01 01:02");
        assert_eq!(format_datetime_ms(1_700_000_000_000), "2023-11-14 22:13");
        assert_eq!(format_datetime_ms(951_782_400_000), "2000-02-29 00:00");
    }

    #[test]
    fn double_click_count_rules() {
        assert!(!is_double_click_count(0));
        assert!(!is_double_click_count(1));
        assert!(is_double_click_count(2));
        assert!(is_double_click_count(3));
    }

    #[test]
    fn reply_jump_index_rules() {
        // Storage is newest-first; render order is oldest-first.
        let ids = vec![
            "newest".to_string(),
            "middle".to_string(),
            "oldest".to_string(),
        ];
        assert_eq!(reply_jump_index(&ids, "oldest"), Some(0));
        assert_eq!(reply_jump_index(&ids, "middle"), Some(1));
        assert_eq!(reply_jump_index(&ids, "newest"), Some(2));
        assert_eq!(reply_jump_index(&ids, "missing"), None);
        assert_eq!(reply_jump_index(&[], "anything"), None);
    }

    #[test]
    fn tile_speaking_rules() {
        let speaking: std::collections::HashSet<String> =
            ["me".to_string(), "peer".to_string()].into_iter().collect();
        assert!(tile_is_speaking(&speaking, "local", "me"));
        assert!(tile_is_speaking(&speaking, "peer", "me"));
        assert!(!tile_is_speaking(&speaking, "other", "me"));
        assert!(!tile_is_speaking(
            &std::collections::HashSet::new(),
            "local",
            "me"
        ));
    }

    #[test]
    fn thread_title_from_body_rules() {
        assert_eq!(thread_title_from_body("Hello world"), "Hello world");
        assert_eq!(
            thread_title_from_body("first line\nsecond line"),
            "first line"
        );
        assert_eq!(thread_title_from_body("   "), "Thread");
        assert_eq!(thread_title_from_body(""), "Thread");
        let long = "x".repeat(150);
        assert_eq!(thread_title_from_body(&long).chars().count(), 100);
        assert_eq!(thread_title_from_body(" \t padded title  "), "padded title");
    }

    #[test]
    fn edited_suffix_rules() {
        assert_eq!(edited_suffix(None), "");
        assert_eq!(edited_suffix(Some(1_700_000_000_000)), " (edited)");
    }

    #[test]
    fn attachment_download_naming_rules() {
        assert_eq!(
            attachment_download_name(
                "http://127.0.0.1:3900/attachments/uploads/f1/photo.png?X-Amz-Signature=abc",
                "f1"
            ),
            "photo.png"
        );
        assert_eq!(
            attachment_download_name("http://h/a/b/my report (2).pdf", "f9"),
            "my report (2).pdf"
        );
        assert_eq!(attachment_download_name("http://h/a/b/", "f9"), "f9");
        assert_eq!(attachment_download_name("http://h/a/..", "f9"), "f9");
        assert_eq!(
            attachment_download_name("http://h/a/..\\evil\\file.txt", "f9"),
            "file.txt"
        );

        let dir =
            std::env::temp_dir().join(format!("discord-download-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_download_path(&dir, "a.txt"), dir.join("a.txt"));
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        assert_eq!(unique_download_path(&dir, "a.txt"), dir.join("a (1).txt"));
        std::fs::write(dir.join("a (1).txt"), b"x").unwrap();
        assert_eq!(unique_download_path(&dir, "a.txt"), dir.join("a (2).txt"));
        assert_eq!(unique_download_path(&dir, "noext"), dir.join("noext"));
        std::fs::write(dir.join("noext"), b"x").unwrap();
        assert_eq!(unique_download_path(&dir, "noext"), dir.join("noext (1)"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_load_older_rules() {
        // At the very top, armed, more history available, full page loaded.
        assert!(auto_load_fires(0, true, false, 50));
        // Not at the top yet.
        assert!(!auto_load_fires(3, true, false, 50));
        // Already fired for this arrival at the top.
        assert!(!auto_load_fires(0, false, false, 50));
        // History exhausted.
        assert!(!auto_load_fires(0, true, true, 50));
        // Short first page: nothing more to load.
        assert!(!auto_load_fires(0, true, false, 12));
    }

    #[test]
    fn typing_summary_formatting() {
        assert_eq!(format_typing_summary(&[]), None);
        assert_eq!(
            format_typing_summary(&["Alice".to_string()]).as_deref(),
            Some("Alice is typing\u{2026}")
        );
        assert_eq!(
            format_typing_summary(&["Alice".to_string(), "Bob".to_string()]).as_deref(),
            Some("Alice and Bob are typing\u{2026}")
        );
        assert_eq!(
            format_typing_summary(&["Alice".to_string(), "Bob".to_string(), "Carol".to_string()])
                .as_deref(),
            Some("Alice, Bob and Carol are typing\u{2026}")
        );
        assert_eq!(
            format_typing_summary(&[
                "Alice".to_string(),
                "Bob".to_string(),
                "Carol".to_string(),
                "Dan".to_string(),
                "Eve".to_string()
            ])
            .as_deref(),
            Some("Alice, Bob and 3 others are typing\u{2026}")
        );

        let mut typing = std::collections::HashMap::new();
        typing.insert("bob".to_string(), 5_000);
        typing.insert("alice".to_string(), 9_000);
        typing.insert("carol".to_string(), 1_000);
        assert_eq!(active_typing_ids(&typing, 4_000), vec!["alice", "bob"]);
        assert!(active_typing_ids(&typing, 9_000).is_empty());
    }

    #[test]
    fn media_toggle_action_rules() {
        // Track published at join: toggling is real-time.
        assert_eq!(media_toggle_action(true, false), MediaToggleAction::Mute);
        assert_eq!(media_toggle_action(true, true), MediaToggleAction::Unmute);
        // No track published: turning on must wait for the next join.
        assert_eq!(
            media_toggle_action(false, true),
            MediaToggleAction::NextJoin
        );
        assert_eq!(media_toggle_action(false, false), MediaToggleAction::Mute);
    }

    #[test]
    fn server_unread_totals_aggregate_channel_counters() {
        use discord_core::read_positions::UnreadCountSummary;
        let counter =
            |kind: &str, id: &str, server: Option<&str>, unread: i64| UnreadCountSummary {
                context_kind: kind.to_string(),
                context_id: id.to_string(),
                server_id: server.map(|s| s.to_string()),
                unread_count: unread,
            };
        let totals = server_unread_totals(&[
            counter("channel", "c1", Some("s1"), 3),
            counter("channel", "c2", Some("s1"), 2),
            counter("channel", "c3", Some("s2"), 7),
            counter("direct", "d1", None, 5),
        ]);
        assert_eq!(totals.get("s1"), Some(&5));
        assert_eq!(totals.get("s2"), Some(&7));
        assert!(!totals.contains_key("d1"));
    }

    #[test]
    fn member_sorting_by_role_then_name() {
        let member = |id: &str, name: &str, role: &str| discord_core::servers::MemberSummary {
            color: None,
            user_id: id.to_string(),
            username: name.to_lowercase(),
            display_name: name.to_string(),
            role: role.to_string(),
            avatar_file_id: None,
            timeout_until_ms: None,
            status_text: String::new(),
        };
        let mut members = vec![
            member("1", "Zoe", "member"),
            member("2", "bob", "admin"),
            member("3", "Alice", "owner"),
            member("4", "carol", "member"),
        ];
        sort_members_by_role(&mut members);
        let order: Vec<&str> = members.iter().map(|m| m.display_name.as_str()).collect();
        assert_eq!(order, vec!["Alice", "bob", "carol", "Zoe"]);
    }

    #[test]
    fn newest_scroll_target_rules() {
        assert_eq!(newest_scroll_target(0), None);
        assert_eq!(newest_scroll_target(1), Some(0));
        assert_eq!(newest_scroll_target(50), Some(49));
    }

    #[test]
    fn older_page_merge_rules() {
        let mut existing = vec!["m3".to_string(), "m2".to_string()];
        let added = append_older_page(
            &mut existing,
            vec!["m2".to_string(), "m1".to_string()],
            |id: &String| id.as_str(),
        );
        assert_eq!(added, 1);
        assert_eq!(existing, vec!["m3", "m2", "m1"]);
        assert_eq!(
            append_older_page(&mut existing, Vec::new(), |id: &String| id.as_str()),
            0
        );

        let stamps = vec![("new".to_string(), 300), ("old".to_string(), 100)];
        assert_eq!(oldest_created_ms(&stamps, |item| item.1), Some(100));
        let empty: Vec<(String, i64)> = Vec::new();
        assert_eq!(oldest_created_ms(&empty, |item| item.1), None);
    }

    #[test]
    fn token_refresh_rules() {
        // Unknown expiry counts as due so legacy sessions refresh once.
        assert!(token_refresh_due(None, 1_000_000));
        assert!(!token_refresh_due(Some(2_000_000), 1_000_000));
        assert!(token_refresh_due(Some(1_000_000), 1_000_000));
        // Refresh 60 s before the server-side expiry (900 s -> 840 s).
        assert_eq!(token_expiry_ms(0, 900), 840_000);
        assert_eq!(token_expiry_ms(5_000, 0), 5_000);
    }

    #[test]
    fn content_type_guessing() {
        assert_eq!(guess_content_type("/tmp/photo.PNG"), "image/png");
        assert_eq!(guess_content_type("scan.jpeg"), "image/jpeg");
        assert_eq!(guess_content_type("notes.md"), "text/plain");
        assert_eq!(
            guess_content_type("archive.zip"),
            "application/octet-stream"
        );
    }

    #[test]
    fn continuation_grouping_rules() {
        let make = |author: &str, at_ms: i64, reply: bool| discord_core::messages::MessageSummary {
            id: format!("m{at_ms}"),
            channel_id: "c".to_string(),
            author_id: author.to_string(),
            body: "hi".to_string(),
            created_at_ms: at_ms,
            edited_at_ms: None,
            attachment_ids: Vec::new(),
            reply_to_id: reply.then(|| "other".to_string()),
            webhook_name: None,
        };
        let first = make("alice", 1_000_000, false);
        assert!(is_continuation(&first, &make("alice", 1_060_000, false)));
        assert!(!is_continuation(&first, &make("bob", 1_060_000, false)));
        assert!(!is_continuation(&first, &make("alice", 1_060_000, true)));
        assert!(!is_continuation(
            &first,
            &make("alice", 1_000_000 + 6 * 60 * 1000, false)
        ));
    }

    #[test]
    fn typing_is_throttled_to_three_seconds() {
        assert!(typing_due(None, 1_000));
        assert!(!typing_due(Some(1_000), 3_999));
        assert!(typing_due(Some(1_000), 4_000));
    }

    #[test]
    fn decodes_a_png_image() {
        // 1x1 transparent PNG.
        let png: Vec<u8> = vec![
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 10, 73, 68, 65, 84, 120, 156, 99, 0, 1, 0, 0,
            5, 0, 1, 13, 10, 45, 180, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let image = decode_image(&png).unwrap();
        assert_eq!(image.frame_count(), 1);
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (1, 1));
    }

    #[test]
    fn builds_a_thumbnail_preserving_aspect_ratio() {
        use std::io::Cursor;

        let source = image::DynamicImage::ImageRgba8(image::ImageBuffer::from_pixel(
            800,
            400,
            image::Rgba([255, 0, 0, 255]),
        ));
        let mut png = Vec::new();
        source
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();

        let thumbnail = super::make_thumbnail(&png, 320).unwrap();
        let size = thumbnail.size(0);
        assert_eq!((size.width.0, size.height.0), (320, 160));
    }

    #[test]
    fn groups_reactions_by_emoji_with_counts() {
        let make = |user: &str, emoji: &str| discord_core::reactions::ReactionSummary {
            user_id: user.to_string(),
            message_id: "msg1".to_string(),
            emoji: emoji.to_string(),
        };
        let groups = group_reactions(
            &[make("me", "👍"), make("other", "👍"), make("other", "❤️")],
            "me",
        );
        assert_eq!(
            groups,
            vec![("❤️".to_string(), 1, false), ("👍".to_string(), 2, true)]
        );
    }

    #[test]
    fn formats_utc_clock_time() {
        assert_eq!(format_time_ms(0), "00:00");
        assert_eq!(format_time_ms(3_723_000), "01:02");
        assert_eq!(format_time_ms(86_340_000), "23:59");
    }

    #[test]
    #[ignore = "renders offscreen UI screenshots into $SCREENSHOT_DIR"]
    fn capture_ui_screenshots() {
        use gpui::{px, size, AppContext};

        let dir = std::env::var("SCREENSHOT_DIR")
            .unwrap_or_else(|_| "/tmp/opencode/ui-shots".to_string());
        std::fs::create_dir_all(&dir).unwrap();

        let platform = gpui_platform::current_platform(true);
        let mut cx = gpui::HeadlessAppContext::with_platform(
            platform.text_system(),
            std::sync::Arc::new(()),
            || {
                Ok(Some(
                    Box::new(gpui_renderer_wgpu::WgpuHeadlessRenderer::new()?)
                        as Box<dyn gpui::PlatformHeadlessRenderer>,
                ))
            },
        );

        let auth_window = cx
            .open_window(size(px(1100.0), px(700.0)), |_, cx| {
                cx.new(|cx| {
                    let mut screen = crate::auth_screen::AuthScreen::new(
                        cx,
                        "http://127.0.0.1:8080".to_string(),
                        "Server: ok".to_string(),
                    );
                    let user = discord_core::auth::UserSummary {
                        id: "user-owner".to_string(),
                        email: "moi@example.com".to_string(),
                        username: "moi".to_string(),
                        display_name: "Moi".to_string(),
                        avatar_file_id: None,
                    };
                    screen.seed_signed_in_for_test(
                        user.clone(),
                        crate::session_store::StoredSession {
                            access_token: "token".to_string(),
                            refresh_token: "refresh".to_string(),
                            expires_at_ms: None,
                            device_id: Some("device-1".to_string()),
                            user,
                        },
                    );
                    screen
                })
            })
            .expect("open auth window");
        cx.run_until_parked();
        let auth_image = cx
            .capture_screenshot(auth_window.into())
            .expect("capture auth screenshot");
        auth_image.save(format!("{dir}/auth.png")).unwrap();

        let home_window = cx
            .open_window(size(px(1100.0), px(700.0)), |_, cx| {
                cx.new(|cx| {
                    let mut screen = HomeScreen::new(
                        cx,
                        "http://127.0.0.1:8080".to_string(),
                        "token".to_string(),
                        "user-owner".to_string(),
                        "device-1".to_string(),
                    );
                    screen.servers = vec![discord_core::servers::ServerSummary {
                        id: "srv1".to_string(),
                        name: "Communauté du samedi".to_string(),
                        encryption_mode: "unencrypted".to_string(),
                        owner_id: "user-owner".to_string(),
                        role: "owner".to_string(),
                        icon_file_id: None,
                    }];
                    screen.selected_server_id = Some("srv1".to_string());
                    screen.channels = vec![
                        discord_core::servers::ChannelSummary {
                            id: "chan1".to_string(),
                            server_id: "srv1".to_string(),
                            name: "général".to_string(),
                            kind: "text".to_string(),
                            position: 0,
                            category_id: Some("cat1".to_string()),
                            is_private: false,
                            parent_id: None,
                            thread_root_message_id: None,
                            topic: "Bienvenue à tous !".to_string(),
                            slowmode_seconds: 0,
                            locked: false,
                        },
                        discord_core::servers::ChannelSummary {
                            id: "chan2".to_string(),
                            server_id: "srv1".to_string(),
                            name: "salon-vocal".to_string(),
                            kind: "voice".to_string(),
                            position: 1,
                            category_id: None,
                            is_private: false,
                            parent_id: None,
                            thread_root_message_id: None,
                            topic: String::new(),
                            slowmode_seconds: 0,
                            locked: false,
                        },
                    ];
                    screen.categories = vec![discord_core::servers::CategorySummary {
                        id: "cat1".to_string(),
                        server_id: "srv1".to_string(),
                        name: "Textuels".to_string(),
                        position: 0,
                    }];
                    screen.selected_channel_id = Some("chan1".to_string());
                    screen.show_server_tools = false;
                    screen.show_new_server = false;
                    screen.voice_counts.insert("chan2".to_string(), 2);
                    screen.unread_counts.insert("channel:chan2".to_string(), 3);

                    screen.server_members = vec![
                        discord_core::servers::MemberSummary {
                            color: None,
                            user_id: "user-owner".to_string(),
                            username: "moi".to_string(),
                            display_name: "Moi".to_string(),
                            role: "owner".to_string(),
                            avatar_file_id: None,
                            timeout_until_ms: None,
                            status_text: String::new(),
                        },
                        discord_core::servers::MemberSummary {
                            color: Some(0x57f287),
                            user_id: "user2".to_string(),
                            username: "marie".to_string(),
                            display_name: "Marie Dupont".to_string(),
                            role: "member".to_string(),
                            avatar_file_id: None,
                            timeout_until_ms: None,
                            status_text: "En réunion".to_string(),
                        },
                    ];
                    screen.channel_members = vec![
                        discord_core::servers::MemberSummary {
                            color: None,
                            user_id: "user2".to_string(),
                            username: "marie".to_string(),
                            display_name: "Marie Dupont".to_string(),
                            role: "member".to_string(),
                            avatar_file_id: None,
                            timeout_until_ms: None,
                            status_text: String::new(),
                        },
                    ];
                    screen
                        .typing_authors
                        .insert("user2".to_string(), crate::home_screen::now_ms() + 60_000);
                    screen.messages = vec![
                        discord_core::messages::MessageSummary {
                            id: "msg2".to_string(),
                            channel_id: "chan1".to_string(),
                            author_id: "user2".to_string(),
                            body: "Merci, tout fonctionne parfaitement.".to_string(),
                            created_at_ms: 3_780_000,
                            edited_at_ms: Some(3_800_000),
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            webhook_name: None,
                        },
                        discord_core::messages::MessageSummary {
                            id: "msg3".to_string(),
                            channel_id: "chan1".to_string(),
                            author_id: "user-owner".to_string(),
                            body: "On d\u{00e9}ploie ce soir.".to_string(),
                            created_at_ms: 3_750_000,
                            edited_at_ms: None,
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            webhook_name: None,
                        },
                        discord_core::messages::MessageSummary {
                            id: "msg1".to_string(),
                            channel_id: "chan1".to_string(),
                            author_id: "user-owner".to_string(),
                            body: "Bienvenue **sur le serveur** ! Voir https://example.com/aide ||mot secret||"
                                .to_string(),
                            created_at_ms: 3_723_000,
                            edited_at_ms: None,
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            webhook_name: None,
                        },
                    ];
                    screen.pinned_messages = vec![discord_core::servers::PinnedMessageSummary {
                        message_id: "msg2".to_string(),
                        kind: "text".to_string(),
                        pinned_by: "user-owner".to_string(),
                        pinned_by_display_name: "Moi".to_string(),
                        pinned_at_ms: 3_800_000,
                        author_id: "user2".to_string(),
                        author_display_name: "Marie Dupont".to_string(),
                        body: Some("Merci, tout fonctionne parfaitement.".to_string()),
                        ciphertext_b64: None,
                        message_created_at_ms: 3_780_000,
                    }];
                    screen.show_pinned = true;
                    screen.show_saved = true;
                    screen.profile_user = Some(discord_core::servers::MemberSummary {
                        color: None,
                        user_id: "user2".to_string(),
                        username: "marie".to_string(),
                        display_name: "Marie Dupont".to_string(),
                        role: "member".to_string(),
                        avatar_file_id: None,
                        timeout_until_ms: None,
                        status_text: "En reunion".to_string(),
                    });
                    screen.saved_messages = vec![discord_core::messages::SavedMessageSummary {
                        kind: "channel".to_string(),
                        context_id: "chan1".to_string(),
                        message_id: "msg2".to_string(),
                        created_at_ms: 3_780_000,
                    }];
                    screen.hovered_message = Some("msg2".to_string());
                    screen.show_quick_switch = true;
                    screen.show_shortcuts = true;

                    screen.polls_by_message.insert(
                        "msg2".to_string(),
                        discord_core::messages::PollSummary {
                            id: "poll1".to_string(),
                            channel_id: "chan1".to_string(),
                            message_id: "msg2".to_string(),
                            question: "On valide le déploiement ?".to_string(),
                            created_by: "user-owner".to_string(),
                            options: vec![
                                discord_core::messages::PollOptionSummary {
                                    id: "opt1".to_string(),
                                    label: "Oui".to_string(),
                                    votes: 2,
                                },
                                discord_core::messages::PollOptionSummary {
                                    id: "opt2".to_string(),
                                    label: "Non".to_string(),
                                    votes: 1,
                                },
                            ],
                            total_votes: 3,
                            user_vote_option_id: Some("opt1".to_string()),
                            expires_at_ms: None,
                        },
                    );
                    screen.unread_boundary_ms = Some(3_723_500);
                    screen.status = "2 message(s)".to_string();
                    screen
                })
            })
            .expect("open home window");
        cx.run_until_parked();
        home_window
            .update(&mut cx, |screen, _, cx| {
                screen.show_pinned = false;
                screen.show_saved = false;
                screen.profile_user = None;
                screen.show_quick_switch = false;
                screen.show_shortcuts = false;
                screen.hovered_message = Some("msg2".to_string());
                screen.hovered_channel = Some("chan1".to_string());
                screen.hovered_category = Some("cat1".to_string());
                cx.notify();
            })
            .expect("update home window for hover screenshot");
        cx.run_until_parked();
        let home_image = cx
            .capture_screenshot(home_window.into())
            .expect("capture home screenshot");
        home_image.save(format!("{dir}/home.png")).unwrap();

        let direct_window = cx
            .open_window(size(px(1100.0), px(700.0)), |_, cx| {
                cx.new(|cx| {
                    let mut screen = HomeScreen::new(
                        cx,
                        "http://127.0.0.1:8080".to_string(),
                        "token".to_string(),
                        "user-owner".to_string(),
                        "device-1".to_string(),
                    );
                    screen.mode = HomeMode::Direct;
                    screen.direct_conversations =
                        vec![discord_core::conversations::DirectConversationListItem {
                            conversation_id: "conv1".to_string(),
                            peer_user_id: "user2".to_string(),
                            peer_username: "marie".to_string(),
                            peer_display_name: "Marie Dupont".to_string(),
                        }];
                    screen.selected_conversation_id = Some("conv1".to_string());
                    screen.hovered_conversation = Some("conv1".to_string());
                    screen.show_pinned = false;
                    screen.pinned_messages = vec![discord_core::servers::PinnedMessageSummary {
                        message_id: "dmsg1".to_string(),
                        kind: "direct".to_string(),
                        pinned_by: "user-owner".to_string(),
                        pinned_by_display_name: "Moi".to_string(),
                        pinned_at_ms: 3_790_000,
                        author_id: "user2".to_string(),
                        author_display_name: "Marie Dupont".to_string(),
                        body: None,
                        ciphertext_b64: None,
                        message_created_at_ms: 3_780_000,
                    }];
                    screen
                        .pinned_plaintext
                        .insert("dmsg1".to_string(), "Message epingle en DM".to_string());
                    screen.unread_counts.insert("direct:conv1".to_string(), 3);
                    screen.selected_peer = Some(discord_core::auth::UserSummary {
                        id: "user2".to_string(),
                        email: "marie@example.com".to_string(),
                        username: "marie".to_string(),
                        display_name: "Marie Dupont".to_string(),
                        avatar_file_id: None,
                    });
                    screen.online_users.insert("user2".to_string());
                    screen.direct_messages = vec![
                        discord_core::conversations::DirectMessageSummary {
                            id: "dmsg2".to_string(),
                            conversation_id: "conv1".to_string(),
                            sender_user_id: "user-owner".to_string(),
                            ciphertext_b64: String::new(),
                            created_at_ms: 3_724_000,
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            edited_at_ms: Some(3_725_000),
                        },
                        discord_core::conversations::DirectMessageSummary {
                            id: "dmsg1".to_string(),
                            conversation_id: "conv1".to_string(),
                            sender_user_id: "user2".to_string(),
                            ciphertext_b64: String::new(),
                            created_at_ms: 3_723_000,
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            edited_at_ms: None,
                        },
                    ];
                    screen.direct_plaintext.insert(
                        "dmsg1".to_string(),
                        "Salut ! Tu as vu la nouvelle version ?".to_string(),
                    );
                    screen.direct_plaintext.insert(
                        "dmsg2".to_string(),
                        "Oui, je viens de la pousser !".to_string(),
                    );
                    screen
                        .typing_authors
                        .insert("user2".to_string(), crate::home_screen::now_ms() + 60_000);
                    screen
                })
            })
            .expect("open direct window");
        cx.run_until_parked();
        let direct_image = cx
            .capture_screenshot(direct_window.into())
            .expect("capture direct screenshot");
        direct_image.save(format!("{dir}/direct.png")).unwrap();

        let group_window = cx
            .open_window(size(px(1100.0), px(700.0)), |_, cx| {
                cx.new(|cx| {
                    let mut screen = HomeScreen::new(
                        cx,
                        "http://127.0.0.1:8080".to_string(),
                        "token".to_string(),
                        "user-owner".to_string(),
                        "device-1".to_string(),
                    );
                    screen.mode = HomeMode::Groups;
                    screen.groups = vec![discord_core::groups::GroupSummary {
                        id: "grp1".to_string(),
                        name: "Équipe projet".to_string(),
                        created_by: "user-owner".to_string(),
                        participant_count: 3,
                    }];
                    screen.selected_group_id = Some("grp1".to_string());
                    screen.hovered_conversation = Some("grp1".to_string());
                    screen.unread_counts.insert("group:grp1".to_string(), 2);
                    screen.group_messages = vec![
                        discord_core::groups::GroupMessageSummary {
                            id: "gmsg2".to_string(),
                            conversation_id: "grp1".to_string(),
                            sender_user_id: "user-owner".to_string(),
                            ciphertext_b64: String::new(),
                            created_at_ms: 3_781_000,
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            edited_at_ms: None,
                        },
                        discord_core::groups::GroupMessageSummary {
                            id: "gmsg1".to_string(),
                            conversation_id: "grp1".to_string(),
                            sender_user_id: "user2".to_string(),
                            ciphertext_b64: String::new(),
                            created_at_ms: 3_780_000,
                            attachment_ids: Vec::new(),
                            reply_to_id: None,
                            edited_at_ms: None,
                        },
                    ];
                    screen.group_plaintext.insert(
                        "gmsg1".to_string(),
                        "On se retrouve à 14h pour la démo.".to_string(),
                    );
                    screen.group_plaintext.insert(
                        "gmsg2".to_string(),
                        "Parfait, j'apporte les captures.".to_string(),
                    );
                    screen.group_members = vec![discord_core::servers::MemberSummary {
                        color: None,
                        user_id: "user2".to_string(),
                        username: "marie".to_string(),
                        display_name: "Marie Dupont".to_string(),
                        role: "member".to_string(),
                        avatar_file_id: None,
                        timeout_until_ms: None,
                        status_text: "En réunion".to_string(),
                    }];
                    screen
                        .typing_authors
                        .insert("user2".to_string(), crate::home_screen::now_ms() + 60_000);
                    screen
                })
            })
            .expect("open group window");
        cx.run_until_parked();
        let group_image = cx
            .capture_screenshot(group_window.into())
            .expect("capture group screenshot");
        group_image.save(format!("{dir}/group.png")).unwrap();
    }
}
