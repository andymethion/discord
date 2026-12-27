pub mod attachments_api;
pub mod auth;
pub mod config;
pub mod conversations;
pub mod conversations_api;
pub mod db;
pub mod files;
pub mod friends;
pub mod groups;
pub mod groups_api;
pub mod messages;
pub mod messages_api;
pub mod reactions;
pub mod reactions_api;
pub mod read_positions;
pub mod read_positions_api;
pub mod realtime;
pub mod saved;
pub mod search_api;
pub mod search_index;
pub mod servers;
pub mod servers_api;
pub mod voice;
pub mod voice_api;
pub mod webhooks;

use axum::{routing::get, Json, Router};
use config::Config;
use discord_core::health::HealthResponse;
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub scylla: Option<std::sync::Arc<scylla::client::session::Session>>,
    pub events_tx: tokio::sync::broadcast::Sender<realtime::RealtimeEvent>,
    pub valkey: Option<redis::aio::MultiplexedConnection>,
    pub s3: Option<aws_sdk_s3::Client>,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/ws", get(realtime::websocket_handler))
        .route("/auth/register", axum::routing::post(auth::api::register))
        .route("/auth/login", axum::routing::post(auth::api::login))
        .route("/auth/refresh", axum::routing::post(auth::api::refresh))
        .route("/auth/logout", axum::routing::post(auth::api::logout))
        .route("/auth/me", get(auth::api::me).patch(auth::api::update_me))
        .route(
            "/auth/me/status",
            axum::routing::patch(auth::api::update_status),
        )
        .route(
            "/auth/me/avatar/presign",
            axum::routing::post(auth::api::presign_avatar),
        )
        .route(
            "/auth/me/avatar/complete",
            axum::routing::post(auth::api::complete_avatar),
        )
        .route("/users/blocked", get(auth::api::list_blocked_users_handler))
        .route(
            "/users/{id}/block",
            axum::routing::post(auth::api::block_user_handler)
                .delete(auth::api::unblock_user_handler),
        )
        .route("/users/search", get(auth::api::search_users_handler))
        .route("/friends", get(friends::list_friends_handler))
        .route(
            "/friends/requests",
            get(friends::list_friend_requests_handler).post(friends::send_friend_request_handler),
        )
        .route(
            "/friends/requests/{id}/accept",
            axum::routing::post(friends::accept_friend_request_handler),
        )
        .route(
            "/friends/requests/{id}/decline",
            axum::routing::post(friends::decline_friend_request_handler),
        )
        .route(
            "/users/{id}/devices",
            get(auth::api::list_user_devices_handler),
        )
        .route(
            "/auth/recovery-vault",
            axum::routing::put(auth::api::set_recovery_vault).get(auth::api::get_recovery_vault),
        )
        .route(
            "/devices",
            axum::routing::post(auth::api::register_device).get(auth::api::list_devices),
        )
        .route(
            "/devices/{id}/revoke",
            axum::routing::post(auth::api::revoke_device),
        )
        .route(
            "/devices/{id}/key-packages",
            axum::routing::post(auth::api::publish_key_package),
        )
        .route(
            "/devices/{id}/key-packages/next",
            get(auth::api::fetch_next_key_package),
        )
        .route(
            "/servers",
            axum::routing::post(servers_api::create_server_handler).get(servers_api::list_servers),
        )
        .route(
            "/servers/join",
            axum::routing::post(servers_api::join_server),
        )
        .route(
            "/servers/{id}/channels",
            axum::routing::post(servers_api::create_channel_handler)
                .get(servers_api::list_channels),
        )
        .route(
            "/servers/{id}",
            axum::routing::patch(servers_api::rename_server_handler)
                .delete(servers_api::delete_server_handler),
        )
        .route(
            "/servers/{id}/icon/presign",
            axum::routing::post(servers_api::presign_server_icon_handler),
        )
        .route(
            "/servers/{id}/icon/complete",
            axum::routing::post(servers_api::complete_server_icon_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}",
            axum::routing::patch(servers_api::rename_channel_handler)
                .delete(servers_api::delete_channel_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/lock",
            axum::routing::patch(servers_api::set_channel_lock_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/slowmode",
            axum::routing::patch(servers_api::set_slowmode_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/topic",
            axum::routing::patch(servers_api::set_channel_topic_handler),
        )
        .route("/servers/{id}/members", get(servers_api::list_members))
        .route(
            "/servers/{id}/members/{user_id}/ban",
            axum::routing::post(servers_api::ban_member_handler),
        )
        .route(
            "/servers/{id}/bans",
            axum::routing::get(servers_api::list_bans_handler),
        )
        .route(
            "/servers/{id}/bans/{user_id}",
            axum::routing::delete(servers_api::unban_member_handler),
        )
        .route(
            "/servers/{id}/members/{user_id}/timeout",
            axum::routing::patch(servers_api::set_member_timeout_handler),
        )
        .route(
            "/servers/{id}/members/{user_id}",
            axum::routing::delete(servers_api::remove_member_handler),
        )
        .route(
            "/servers/{id}/invites",
            axum::routing::post(servers_api::create_invite_handler)
                .get(servers_api::list_invites_handler),
        )
        .route(
            "/servers/{id}/invites/{invite_id}",
            axum::routing::delete(servers_api::revoke_invite_handler),
        )
        .route(
            "/servers/{server_id}/channels/{channel_id}/messages",
            axum::routing::post(messages_api::send_message).get(messages_api::list_messages),
        )
        .route(
            "/servers/{server_id}/channels/{channel_id}/polls",
            axum::routing::post(messages_api::create_poll_handler)
                .get(messages_api::list_polls_handler),
        )
        .route(
            "/servers/{server_id}/channels/{channel_id}/polls/{poll_id}",
            axum::routing::get(messages_api::get_poll_handler)
                .delete(messages_api::delete_poll_handler),
        )
        .route(
            "/servers/{server_id}/channels/{channel_id}/polls/{poll_id}/vote",
            axum::routing::post(messages_api::vote_poll_handler),
        )
        .route(
            "/servers/{server_id}/channels/{channel_id}/messages/{message_id}",
            axum::routing::put(messages_api::edit_message).delete(messages_api::delete_message),
        )
        .route(
            "/conversations/direct",
            axum::routing::post(conversations_api::create_direct_conversation)
                .get(conversations_api::list_direct_conversations_handler),
        )
        .route(
            "/conversations/direct/{id}/close",
            axum::routing::post(conversations_api::close_direct_conversation_handler),
        )
        .route(
            "/conversations/direct/pending-welcomes",
            get(conversations_api::list_pending_welcomes_handler),
        )
        .route(
            "/conversations/direct/{id}/welcome",
            axum::routing::post(conversations_api::store_welcome_handler),
        )
        .route(
            "/conversations/direct/welcomes/{id}/consumed",
            axum::routing::post(conversations_api::mark_welcome_consumed_handler),
        )
        .route(
            "/conversations/direct/{id}/voice/token",
            axum::routing::post(voice_api::join_dm_voice_handler),
        )
        .route(
            "/conversations/direct/{id}/pins",
            axum::routing::post(conversations_api::pin_direct_message_handler)
                .get(conversations_api::list_direct_pins_handler),
        )
        .route(
            "/conversations/direct/{id}/pins/{message_id}",
            axum::routing::delete(conversations_api::unpin_direct_message_handler),
        )
        .route(
            "/conversations/direct/{id}/commits",
            axum::routing::post(conversations_api::store_commit_handler)
                .get(conversations_api::list_commits_handler),
        )
        .route(
            "/conversations/direct/{id}/messages",
            axum::routing::post(conversations_api::send_direct_message_handler)
                .get(conversations_api::list_direct_messages_handler),
        )
        .route(
            "/conversations/direct/{id}/messages/{message_id}",
            axum::routing::patch(conversations_api::edit_direct_message_handler)
                .delete(conversations_api::delete_direct_message_handler),
        )
        .route(
            "/groups",
            axum::routing::post(groups_api::create_group).get(groups_api::list_groups),
        )
        .route(
            "/groups/{id}",
            axum::routing::patch(groups_api::rename_group),
        )
        .route(
            "/groups/{id}/close",
            axum::routing::post(groups_api::close_group),
        )
        .route(
            "/groups/pending-welcomes",
            get(groups_api::list_pending_welcomes),
        )
        .route(
            "/groups/welcomes/{id}/consumed",
            axum::routing::post(groups_api::mark_welcome_consumed),
        )
        .route(
            "/groups/{id}/members",
            axum::routing::post(groups_api::add_member).get(groups_api::list_members),
        )
        .route(
            "/groups/{id}/members/{user_id}",
            axum::routing::delete(groups_api::remove_member),
        )
        .route(
            "/groups/{id}/welcomes",
            axum::routing::post(groups_api::store_welcome),
        )
        .route(
            "/groups/{id}/voice/token",
            axum::routing::post(voice_api::join_group_voice_handler),
        )
        .route(
            "/groups/{id}/pins",
            axum::routing::post(groups_api::pin_group_message_handler)
                .get(groups_api::list_group_pins_handler),
        )
        .route(
            "/groups/{id}/pins/{message_id}",
            axum::routing::delete(groups_api::unpin_group_message_handler),
        )
        .route(
            "/groups/{id}/commits",
            axum::routing::post(groups_api::store_commit).get(groups_api::list_commits),
        )
        .route(
            "/groups/{id}/messages",
            axum::routing::post(groups_api::send_group_message)
                .get(groups_api::list_group_messages),
        )
        .route(
            "/groups/{id}/messages/{message_id}",
            axum::routing::patch(groups_api::edit_group_message)
                .delete(groups_api::delete_group_message),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/voice/join",
            axum::routing::post(voice_api::join_voice_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/voice/leave",
            axum::routing::post(voice_api::leave_voice_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/voice/participants",
            axum::routing::get(voice_api::list_voice_participants_handler),
        )
        .route(
            "/servers/{id}/audit",
            axum::routing::get(servers_api::list_audit_handler),
        )
        .route(
            "/saved-messages",
            axum::routing::post(saved::save_message_handler)
                .get(saved::list_saved_messages_handler),
        )
        .route(
            "/saved-messages/{kind}/{context_id}/{message_id}",
            axum::routing::delete(saved::remove_saved_message_handler),
        )
        .route(
            "/servers/{id}/search",
            axum::routing::get(search_api::search_server_handler),
        )
        .route(
            "/servers/{id}/search/backfill",
            axum::routing::post(search_api::backfill_search_handler),
        )
        .route(
            "/servers/{id}/categories",
            axum::routing::post(servers_api::create_category_handler)
                .get(servers_api::list_categories_handler),
        )
        .route(
            "/servers/{id}/categories/{category_id}",
            axum::routing::patch(servers_api::update_category_handler)
                .delete(servers_api::delete_category_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/category",
            axum::routing::post(servers_api::assign_channel_category_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/accessible-members",
            axum::routing::get(servers_api::list_accessible_channel_members_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/webhooks",
            axum::routing::post(webhooks::create_webhook_handler)
                .get(webhooks::list_webhooks_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/webhooks/{webhook_id}",
            axum::routing::delete(webhooks::delete_webhook_handler),
        )
        .route(
            "/webhooks/{id}/execute",
            axum::routing::post(webhooks::execute_webhook_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/members",
            axum::routing::post(servers_api::add_channel_member_handler)
                .get(servers_api::list_channel_members_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/members/{user_id}",
            axum::routing::delete(servers_api::remove_channel_member_handler),
        )
        .route(
            "/servers/{id}/roles",
            axum::routing::post(servers_api::create_role_handler)
                .get(servers_api::list_roles_handler),
        )
        .route(
            "/servers/{id}/roles/{role_id}",
            axum::routing::patch(servers_api::update_role_handler)
                .delete(servers_api::delete_role_handler),
        )
        .route(
            "/servers/{id}/members/{user_id}/roles",
            axum::routing::post(servers_api::assign_role_handler),
        )
        .route(
            "/servers/{id}/members/{user_id}/roles/{role_id}",
            axum::routing::delete(servers_api::remove_role_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/tags",
            axum::routing::post(servers_api::create_forum_tag_handler)
                .get(servers_api::list_forum_tags_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/topics",
            axum::routing::get(servers_api::list_forum_topics_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/topics/{topic_id}/tags",
            axum::routing::post(servers_api::assign_forum_tag_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/threads",
            axum::routing::post(servers_api::create_thread_handler)
                .get(servers_api::list_threads_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/roles",
            axum::routing::post(servers_api::grant_channel_role_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/roles/{role_id}",
            axum::routing::delete(servers_api::revoke_channel_role_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/welcomes",
            axum::routing::post(servers_api::store_channel_welcome_handler),
        )
        .route(
            "/channel-welcomes/pending",
            get(servers_api::list_pending_channel_welcomes_handler),
        )
        .route(
            "/channel-welcomes/{id}/consumed",
            axum::routing::post(servers_api::mark_channel_welcome_consumed_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/commits",
            axum::routing::post(servers_api::store_channel_commit_handler)
                .get(servers_api::list_channel_commits_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/encrypted-messages",
            axum::routing::post(servers_api::send_encrypted_channel_message_handler)
                .get(servers_api::list_encrypted_channel_messages_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/pins",
            axum::routing::post(servers_api::pin_message_handler)
                .get(servers_api::list_pinned_messages_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/pins/{message_id}",
            axum::routing::delete(servers_api::unpin_message_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/encrypted-messages/{message_id}",
            axum::routing::patch(servers_api::edit_encrypted_channel_message_handler)
                .delete(servers_api::delete_encrypted_channel_message_handler),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/attachments/presign",
            axum::routing::post(attachments_api::presign_upload),
        )
        .route(
            "/servers/{id}/channels/{channel_id}/attachments/{file_id}/complete",
            axum::routing::post(attachments_api::complete_upload),
        )
        .route(
            "/conversations/direct/{id}/attachments/presign",
            axum::routing::post(attachments_api::presign_direct_upload),
        )
        .route(
            "/conversations/direct/{id}/attachments/{file_id}/complete",
            axum::routing::post(attachments_api::complete_direct_upload),
        )
        .route(
            "/groups/{id}/attachments/presign",
            axum::routing::post(attachments_api::presign_group_upload),
        )
        .route(
            "/groups/{id}/attachments/{file_id}/complete",
            axum::routing::post(attachments_api::complete_group_upload),
        )
        .route(
            "/files/{file_id}/download-url",
            axum::routing::get(attachments_api::download_url),
        )
        .route(
            "/read-positions",
            axum::routing::post(read_positions_api::mark_read_handler)
                .get(read_positions_api::list_read_positions_handler),
        )
        .route(
            "/unread-counters",
            axum::routing::get(read_positions_api::unread_counters_handler),
        )
        .route(
            "/reactions",
            axum::routing::post(reactions_api::add_reaction_handler)
                .delete(reactions_api::remove_reaction_handler)
                .get(reactions_api::list_reactions_handler),
        )
        .with_state(state)
}
