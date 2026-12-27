use base64::{engine::general_purpose::STANDARD, Engine};
use discord_core::auth::{
    AuthResponse, DeviceSummary, KeyPackageResponse, LoginRequest, LogoutRequest,
    PublishKeyPackageRequest, RecoveryVaultResponse, RefreshRequest, RegisterDeviceRequest,
    RegisterRequest, SetRecoveryVaultRequest, UserSummary,
};
use discord_core::conversations::{
    CreateDirectConversationRequest, DirectConversationResponse, DirectMessageSummary,
    PendingWelcomeSummary, SendDirectMessageRequest, StoreWelcomeRequest, StoreWelcomeResponse,
};
use discord_core::groups::{
    AddGroupMemberRequest, CreateGroupRequest, GroupSummary, GroupWelcomeSummary,
    StoreGroupWelcomeRequest,
};
use discord_core::messages::{CreateMessageRequest, MessageSummary};
use discord_core::servers::{
    ChannelCommitSummary, ChannelSummary, ChannelWelcomeSummary, CreateChannelRequest,
    CreateInviteRequest, CreateServerRequest, InviteSummary, JoinServerRequest, MemberSummary,
    ServerSummary, StoreChannelCommitRequest, StoreChannelWelcomeRequest,
};
use serde::Serialize;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub fn register(base_url: &str, request: &RegisterRequest) -> Result<AuthResponse, String> {
    let body = to_json(request)?;
    request_json(base_url, "POST", "/auth/register", Some(&body), None)
}

pub fn login(base_url: &str, email: &str, password: &str) -> Result<AuthResponse, String> {
    let request = LoginRequest {
        email: email.to_string(),
        password: password.to_string(),
    };
    let body = to_json(&request)?;
    request_json(base_url, "POST", "/auth/login", Some(&body), None)
}

pub fn refresh(base_url: &str, refresh_token: &str) -> Result<AuthResponse, String> {
    let request = RefreshRequest {
        refresh_token: refresh_token.to_string(),
    };
    let body = to_json(&request)?;
    request_json(base_url, "POST", "/auth/refresh", Some(&body), None)
}

pub fn logout(base_url: &str, refresh_token: &str) -> Result<(), String> {
    let request = LogoutRequest {
        refresh_token: refresh_token.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(base_url, "POST", "/auth/logout", Some(&body), None)?;
    let body = response;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {body}"));
    }
    Ok(())
}

pub fn me(base_url: &str, access_token: &str) -> Result<UserSummary, String> {
    request_json::<UserSummary>(base_url, "GET", "/auth/me", None, Some(access_token))
}

pub fn presign_avatar(
    base_url: &str,
    access_token: &str,
    filename: &str,
    content_type: &str,
    size_bytes: i64,
) -> Result<discord_core::servers::PresignAttachmentResponse, String> {
    let request = discord_core::servers::PresignAttachmentRequest {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        size_bytes,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/auth/me/avatar/presign",
        Some(&body),
        Some(access_token),
    )
}

pub fn complete_avatar(
    base_url: &str,
    access_token: &str,
    file_id: &str,
) -> Result<discord_core::auth::UserSummary, String> {
    let request = discord_core::auth::CompleteAvatarRequest {
        file_id: file_id.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/auth/me/avatar/complete",
        Some(&body),
        Some(access_token),
    )
}

pub fn block_user(
    base_url: &str,
    access_token: &str,
    user_id: &str,
) -> Result<discord_core::auth::UserSummary, String> {
    request_json(
        base_url,
        "POST",
        &format!("/users/{user_id}/block"),
        None,
        Some(access_token),
    )
}

pub fn unblock_user(base_url: &str, access_token: &str, user_id: &str) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/users/{user_id}/block"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_blocked_users(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<discord_core::auth::UserSummary>, String> {
    request_json(base_url, "GET", "/users/blocked", None, Some(access_token))
}

pub fn set_status(
    base_url: &str,
    access_token: &str,
    status_text: &str,
) -> Result<discord_core::auth::StatusTextResponse, String> {
    let request = discord_core::auth::SetStatusRequest {
        status_text: status_text.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        "/auth/me/status",
        Some(&body),
        Some(access_token),
    )
}

pub fn update_profile(
    base_url: &str,
    access_token: &str,
    display_name: &str,
) -> Result<UserSummary, String> {
    let request = discord_core::auth::UpdateProfileRequest {
        display_name: display_name.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        "/auth/me",
        Some(&body),
        Some(access_token),
    )
}

fn to_json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

pub fn register_device(
    base_url: &str,
    access_token: &str,
    request: &RegisterDeviceRequest,
) -> Result<DeviceSummary, String> {
    let body = to_json(request)?;
    request_json(
        base_url,
        "POST",
        "/devices",
        Some(&body),
        Some(access_token),
    )
}

pub fn set_recovery_vault(
    base_url: &str,
    access_token: &str,
    ciphertext: &str,
) -> Result<(), String> {
    let request = SetRecoveryVaultRequest {
        ciphertext: ciphertext.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "PUT",
        "/auth/recovery-vault",
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn get_recovery_vault(base_url: &str, access_token: &str) -> Result<Option<String>, String> {
    let response: RecoveryVaultResponse = request_json(
        base_url,
        "GET",
        "/auth/recovery-vault",
        None,
        Some(access_token),
    )?;
    Ok(response.ciphertext)
}

pub fn list_devices(base_url: &str, access_token: &str) -> Result<Vec<DeviceSummary>, String> {
    request_json(base_url, "GET", "/devices", None, Some(access_token))
}

pub fn revoke_device(base_url: &str, access_token: &str, device_id: &str) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/devices/{device_id}/revoke"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn create_server(
    base_url: &str,
    access_token: &str,
    name: &str,
    encryption_mode: Option<&str>,
) -> Result<ServerSummary, String> {
    let request = CreateServerRequest {
        name: name.to_string(),
        encryption_mode: encryption_mode.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/servers",
        Some(&body),
        Some(access_token),
    )
}

pub fn list_servers(base_url: &str, access_token: &str) -> Result<Vec<ServerSummary>, String> {
    request_json(base_url, "GET", "/servers", None, Some(access_token))
}

pub fn join_server(
    base_url: &str,
    access_token: &str,
    code: &str,
) -> Result<ServerSummary, String> {
    let request = JoinServerRequest {
        code: code.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/servers/join",
        Some(&body),
        Some(access_token),
    )
}

pub fn create_channel(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    name: &str,
) -> Result<ChannelSummary, String> {
    create_channel_with_visibility(base_url, access_token, server_id, name, false)
}

pub fn create_channel_with_visibility(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    name: &str,
    is_private: bool,
) -> Result<ChannelSummary, String> {
    create_channel_full(
        base_url,
        access_token,
        server_id,
        name,
        is_private,
        "text",
        0,
    )
}

pub fn create_channel_full(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    name: &str,
    is_private: bool,
    kind: &str,
    slowmode_seconds: i32,
) -> Result<ChannelSummary, String> {
    let request = CreateChannelRequest {
        name: name.to_string(),
        is_private,
        kind: Some(kind.to_string()),
        slowmode_seconds: (slowmode_seconds > 0).then_some(slowmode_seconds),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_channels(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<ChannelSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels"),
        None,
        Some(access_token),
    )
}

pub fn list_invites(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<discord_core::servers::InviteListSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/invites"),
        None,
        Some(access_token),
    )
}

pub fn revoke_invite(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    invite_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/invites/{invite_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn create_invite(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    max_uses: Option<i32>,
    expires_in_seconds: Option<i64>,
) -> Result<InviteSummary, String> {
    let request = CreateInviteRequest {
        max_uses,
        expires_in_seconds,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/invites"),
        Some(&body),
        Some(access_token),
    )
}

pub fn send_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    body: &str,
) -> Result<MessageSummary, String> {
    send_message_with_attachments(
        base_url,
        access_token,
        server_id,
        channel_id,
        body,
        &[],
        None,
    )
}

pub fn send_message_with_attachments(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    body: &str,
    attachment_ids: &[String],
    reply_to_id: Option<&str>,
) -> Result<MessageSummary, String> {
    let request = CreateMessageRequest {
        body: body.to_string(),
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id: reply_to_id.map(str::to_string),
    };
    let payload = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/messages"),
        Some(&payload),
        Some(access_token),
    )
}

pub fn list_messages(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<MessageSummary>, String> {
    let mut path = format!("/servers/{server_id}/channels/{channel_id}/messages?limit={limit}");
    if let Some(before_ms) = before_ms {
        path.push_str(&format!("&before={before_ms}"));
    }
    request_json(base_url, "GET", &path, None, Some(access_token))
}

pub fn edit_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
    body: &str,
) -> Result<MessageSummary, String> {
    let request = CreateMessageRequest {
        body: body.to_string(),
        attachment_ids: Vec::new(),
        reply_to_id: None,
    };
    let payload = to_json(&request)?;
    request_json(
        base_url,
        "PUT",
        &format!("/servers/{server_id}/channels/{channel_id}/messages/{message_id}"),
        Some(&payload),
        Some(access_token),
    )
}

pub fn delete_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/messages/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn publish_key_package(
    base_url: &str,
    access_token: &str,
    device_id: &str,
    key_package: &[u8],
    hash_ref: &[u8],
) -> Result<KeyPackageResponse, String> {
    let request = PublishKeyPackageRequest {
        key_package_b64: STANDARD.encode(key_package),
        hash_ref_b64: STANDARD.encode(hash_ref),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/devices/{device_id}/key-packages"),
        Some(&body),
        Some(access_token),
    )
}

pub fn create_direct_conversation(
    base_url: &str,
    access_token: &str,
    peer_user_id: &str,
    peer_device_id: &str,
) -> Result<DirectConversationResponse, String> {
    let request = CreateDirectConversationRequest {
        peer_user_id: peer_user_id.to_string(),
        peer_device_id: peer_device_id.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/conversations/direct",
        Some(&body),
        Some(access_token),
    )
}

pub fn store_welcome(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    recipient_user_id: &str,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<StoreWelcomeResponse, String> {
    let request = StoreWelcomeRequest {
        recipient_user_id: recipient_user_id.to_string(),
        welcome_b64: STANDARD.encode(welcome_bytes),
        commit_b64: STANDARD.encode(commit_bytes),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/welcome"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_pending_welcomes(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<PendingWelcomeSummary>, String> {
    request_json(
        base_url,
        "GET",
        "/conversations/direct/pending-welcomes",
        None,
        Some(access_token),
    )
}

pub fn mark_welcome_consumed(
    base_url: &str,
    access_token: &str,
    welcome_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/conversations/direct/welcomes/{welcome_id}/consumed"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn send_direct_message(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    ciphertext: &[u8],
) -> Result<DirectMessageSummary, String> {
    send_direct_message_with_attachments(
        base_url,
        access_token,
        conversation_id,
        ciphertext,
        &[],
        None,
    )
}

pub fn send_direct_message_with_attachments(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    ciphertext: &[u8],
    attachment_ids: &[String],
    reply_to_id: Option<&str>,
) -> Result<DirectMessageSummary, String> {
    let request = SendDirectMessageRequest {
        ciphertext_b64: STANDARD.encode(ciphertext),
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id: reply_to_id.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/messages"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_direct_messages(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<DirectMessageSummary>, String> {
    let mut path = format!("/conversations/direct/{conversation_id}/messages?limit={limit}");
    if let Some(before_ms) = before_ms {
        path.push_str(&format!("&before={before_ms}"));
    }
    request_json(base_url, "GET", &path, None, Some(access_token))
}

pub fn edit_direct_message(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    message_id: &str,
    ciphertext: &[u8],
) -> Result<discord_core::conversations::DirectMessageSummary, String> {
    let request = discord_core::conversations::EditDirectMessageRequest {
        ciphertext_b64: STANDARD.encode(ciphertext),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/conversations/direct/{conversation_id}/messages/{message_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_direct_message(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/conversations/direct/{conversation_id}/messages/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn send_friend_request(
    base_url: &str,
    access_token: &str,
    user_id: &str,
) -> Result<discord_core::auth::FriendRequestSummary, String> {
    let request = discord_core::auth::SendFriendRequestRequest {
        user_id: user_id.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/friends/requests",
        Some(&body),
        Some(access_token),
    )
}

pub fn list_friend_requests(
    base_url: &str,
    access_token: &str,
    direction: &str,
) -> Result<Vec<discord_core::auth::FriendRequestSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/friends/requests?direction={direction}"),
        None,
        Some(access_token),
    )
}

pub fn list_friends(base_url: &str, access_token: &str) -> Result<Vec<UserSummary>, String> {
    request_json(base_url, "GET", "/friends", None, Some(access_token))
}

pub fn respond_friend_request(
    base_url: &str,
    access_token: &str,
    request_id: &str,
    accept: bool,
) -> Result<(), String> {
    let action = if accept { "accept" } else { "decline" };
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/friends/requests/{request_id}/{action}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn search_users(
    base_url: &str,
    access_token: &str,
    query: &str,
) -> Result<Vec<UserSummary>, String> {
    let encoded = query
        .chars()
        .map(|ch| match ch {
            ' ' => "%20".to_string(),
            '&' => "%26".to_string(),
            '=' => "%3D".to_string(),
            '#' => "%23".to_string(),
            other => other.to_string(),
        })
        .collect::<String>();
    request_json(
        base_url,
        "GET",
        &format!("/users/search?q={encoded}"),
        None,
        Some(access_token),
    )
}

pub fn list_user_devices(
    base_url: &str,
    access_token: &str,
    user_id: &str,
) -> Result<Vec<DeviceSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/users/{user_id}/devices"),
        None,
        Some(access_token),
    )
}

pub fn close_direct_conversation(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/close"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn pin_direct_message(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    message_id: &str,
) -> Result<discord_core::servers::PinnedMessageSummary, String> {
    let body = to_json(&serde_json::json!({ "message_id": message_id }))?;
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/pins"),
        Some(&body),
        Some(access_token),
    )
}

pub fn unpin_direct_message(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/conversations/direct/{conversation_id}/pins/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_direct_pins(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
) -> Result<Vec<discord_core::servers::PinnedMessageSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/conversations/direct/{conversation_id}/pins"),
        None,
        Some(access_token),
    )
}

pub fn pin_group_message(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    message_id: &str,
) -> Result<discord_core::servers::PinnedMessageSummary, String> {
    let body = to_json(&serde_json::json!({ "message_id": message_id }))?;
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/pins"),
        Some(&body),
        Some(access_token),
    )
}

pub fn unpin_group_message(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/groups/{group_id}/pins/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_group_pins(
    base_url: &str,
    access_token: &str,
    group_id: &str,
) -> Result<Vec<discord_core::servers::PinnedMessageSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/groups/{group_id}/pins"),
        None,
        Some(access_token),
    )
}

pub fn list_direct_conversations(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<discord_core::conversations::DirectConversationListItem>, String> {
    request_json(
        base_url,
        "GET",
        "/conversations/direct",
        None,
        Some(access_token),
    )
}

pub fn fetch_next_key_package(
    base_url: &str,
    access_token: &str,
    device_id: &str,
) -> Result<discord_core::auth::KeyPackageResponse, String> {
    request_json(
        base_url,
        "GET",
        &format!("/devices/{device_id}/key-packages/next"),
        None,
        Some(access_token),
    )
}

pub fn store_commit(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    commit_bytes: &[u8],
) -> Result<discord_core::conversations::CommitSummary, String> {
    let request = discord_core::conversations::StoreCommitRequest {
        commit_b64: STANDARD.encode(commit_bytes),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/commits"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_commits(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
) -> Result<Vec<discord_core::conversations::CommitSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/conversations/direct/{conversation_id}/commits"),
        None,
        Some(access_token),
    )
}

pub fn create_group(
    base_url: &str,
    access_token: &str,
    name: &str,
    member_ids: &[String],
) -> Result<GroupSummary, String> {
    let request = CreateGroupRequest {
        name: name.to_string(),
        member_ids: member_ids.to_vec(),
    };
    let body = to_json(&request)?;
    request_json(base_url, "POST", "/groups", Some(&body), Some(access_token))
}

pub fn set_channel_lock(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    locked: bool,
) -> Result<bool, String> {
    let request = discord_core::servers::SetChannelLockRequest { locked };
    let body = to_json(&request)?;
    let value: serde_json::Value = request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/channels/{channel_id}/lock"),
        Some(&body),
        Some(access_token),
    )?;
    value
        .get("locked")
        .and_then(|v| v.as_bool())
        .ok_or_else(|| "missing locked in response".to_string())
}

pub fn set_member_timeout(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    user_id: &str,
    timeout_seconds: i64,
) -> Result<Option<i64>, String> {
    let request = discord_core::servers::SetTimeoutRequest { timeout_seconds };
    let body = to_json(&request)?;
    let value: serde_json::Value = request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/members/{user_id}/timeout"),
        Some(&body),
        Some(access_token),
    )?;
    Ok(value.get("timeout_until_ms").and_then(|v| v.as_i64()))
}

pub fn set_slowmode(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    seconds: i32,
) -> Result<i32, String> {
    let request = discord_core::servers::SetSlowmodeRequest { seconds };
    let body = to_json(&request)?;
    let value: serde_json::Value = request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/channels/{channel_id}/slowmode"),
        Some(&body),
        Some(access_token),
    )?;
    value
        .get("slowmode_seconds")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32)
        .ok_or_else(|| "missing slowmode_seconds in response".to_string())
}

pub fn close_group(base_url: &str, access_token: &str, group_id: &str) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/groups/{group_id}/close"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn rename_group(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    name: &str,
) -> Result<GroupSummary, String> {
    let request = discord_core::groups::UpdateGroupRequest {
        name: name.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/groups/{group_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_groups(base_url: &str, access_token: &str) -> Result<Vec<GroupSummary>, String> {
    request_json(base_url, "GET", "/groups", None, Some(access_token))
}

pub fn add_group_member(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    user_id: &str,
) -> Result<(), String> {
    let request = AddGroupMemberRequest {
        user_id: user_id.to_string(),
    };
    let body = to_json(&request)?;
    let _: serde_json::Value = request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/members"),
        Some(&body),
        Some(access_token),
    )?;
    Ok(())
}

pub fn remove_group_member(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    user_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/groups/{group_id}/members/{user_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_group_members(
    base_url: &str,
    access_token: &str,
    group_id: &str,
) -> Result<Vec<discord_core::servers::MemberSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/groups/{group_id}/members"),
        None,
        Some(access_token),
    )
}

pub fn store_group_welcome(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    recipient_user_id: &str,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<GroupWelcomeSummary, String> {
    let request = StoreGroupWelcomeRequest {
        recipient_user_id: recipient_user_id.to_string(),
        welcome_b64: STANDARD.encode(welcome_bytes),
        commit_b64: STANDARD.encode(commit_bytes),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/welcomes"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_pending_group_welcomes(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<GroupWelcomeSummary>, String> {
    request_json(
        base_url,
        "GET",
        "/groups/pending-welcomes",
        None,
        Some(access_token),
    )
}

pub fn mark_group_welcome_consumed(
    base_url: &str,
    access_token: &str,
    welcome_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/groups/welcomes/{welcome_id}/consumed"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn store_group_commit(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    commit_bytes: &[u8],
) -> Result<discord_core::conversations::CommitSummary, String> {
    let request = discord_core::conversations::StoreCommitRequest {
        commit_b64: STANDARD.encode(commit_bytes),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/commits"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_group_commits(
    base_url: &str,
    access_token: &str,
    group_id: &str,
) -> Result<Vec<discord_core::conversations::CommitSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/groups/{group_id}/commits"),
        None,
        Some(access_token),
    )
}

pub fn send_group_message(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    ciphertext: &[u8],
) -> Result<discord_core::groups::GroupMessageSummary, String> {
    send_group_message_with_attachments(base_url, access_token, group_id, ciphertext, &[], None)
}

pub fn send_group_message_with_attachments(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    ciphertext: &[u8],
    attachment_ids: &[String],
    reply_to_id: Option<&str>,
) -> Result<discord_core::groups::GroupMessageSummary, String> {
    let request = discord_core::groups::SendGroupMessageRequest {
        ciphertext_b64: STANDARD.encode(ciphertext),
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id: reply_to_id.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/messages"),
        Some(&body),
        Some(access_token),
    )
}

pub fn edit_group_message(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    message_id: &str,
    ciphertext: &[u8],
) -> Result<discord_core::groups::GroupMessageSummary, String> {
    let request = discord_core::groups::EditGroupMessageRequest {
        ciphertext_b64: STANDARD.encode(ciphertext),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/groups/{group_id}/messages/{message_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_group_message(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/groups/{group_id}/messages/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_group_messages(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<discord_core::groups::GroupMessageSummary>, String> {
    let mut path = format!("/groups/{group_id}/messages?limit={limit}");
    if let Some(before_ms) = before_ms {
        path.push_str(&format!("&before={before_ms}"));
    }
    request_json(base_url, "GET", &path, None, Some(access_token))
}

pub fn store_channel_welcome(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    recipient_user_id: &str,
    welcome_bytes: &[u8],
    commit_bytes: &[u8],
) -> Result<ChannelWelcomeSummary, String> {
    let request = StoreChannelWelcomeRequest {
        recipient_user_id: recipient_user_id.to_string(),
        welcome_b64: STANDARD.encode(welcome_bytes),
        commit_b64: STANDARD.encode(commit_bytes),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/welcomes"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_pending_channel_welcomes(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<ChannelWelcomeSummary>, String> {
    request_json(
        base_url,
        "GET",
        "/channel-welcomes/pending",
        None,
        Some(access_token),
    )
}

pub fn mark_channel_welcome_consumed(
    base_url: &str,
    access_token: &str,
    welcome_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/channel-welcomes/{welcome_id}/consumed"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn store_channel_commit(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    commit_bytes: &[u8],
) -> Result<ChannelCommitSummary, String> {
    let request = StoreChannelCommitRequest {
        commit_b64: STANDARD.encode(commit_bytes),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/commits"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_channel_commits(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<ChannelCommitSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/commits"),
        None,
        Some(access_token),
    )
}

pub fn list_server_members(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<MemberSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/members"),
        None,
        Some(access_token),
    )
}

pub fn remove_server_member(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    user_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/members/{user_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn rename_server(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    name: &str,
) -> Result<discord_core::servers::ServerSummary, String> {
    let request = discord_core::servers::UpdateServerRequest {
        name: name.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_server(base_url: &str, access_token: &str, server_id: &str) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn rename_channel(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    name: &str,
) -> Result<discord_core::servers::ChannelSummary, String> {
    let request = discord_core::servers::UpdateChannelRequest {
        name: name.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/channels/{channel_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn set_channel_topic(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    topic: &str,
) -> Result<discord_core::servers::ChannelSummary, String> {
    let request = discord_core::servers::SetChannelTopicRequest {
        topic: topic.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/channels/{channel_id}/topic"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_channel(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn send_encrypted_channel_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    ciphertext: &[u8],
) -> Result<discord_core::servers::EncryptedChannelMessageSummary, String> {
    send_encrypted_channel_message_with_attachments(
        base_url,
        access_token,
        server_id,
        channel_id,
        ciphertext,
        &[],
        None,
    )
}

pub fn send_encrypted_channel_message_with_attachments(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    ciphertext: &[u8],
    attachment_ids: &[String],
    reply_to_id: Option<&str>,
) -> Result<discord_core::servers::EncryptedChannelMessageSummary, String> {
    let request = discord_core::servers::SendEncryptedChannelMessageRequest {
        ciphertext_b64: STANDARD.encode(ciphertext),
        attachment_ids: attachment_ids.to_vec(),
        reply_to_id: reply_to_id.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/encrypted-messages"),
        Some(&body),
        Some(access_token),
    )
}

pub fn edit_encrypted_channel_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
    ciphertext: &[u8],
) -> Result<discord_core::servers::EncryptedChannelMessageSummary, String> {
    let request = discord_core::servers::EditEncryptedChannelMessageRequest {
        ciphertext_b64: STANDARD.encode(ciphertext),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/channels/{channel_id}/encrypted-messages/{message_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_encrypted_channel_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/encrypted-messages/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn presign_server_icon(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    filename: &str,
    content_type: &str,
    size_bytes: i64,
) -> Result<discord_core::servers::PresignAttachmentResponse, String> {
    let request = discord_core::servers::PresignAttachmentRequest {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        size_bytes,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/icon/presign"),
        Some(&body),
        Some(access_token),
    )
}

pub fn complete_server_icon(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    file_id: &str,
) -> Result<discord_core::servers::ServerSummary, String> {
    let request = discord_core::auth::CompleteAvatarRequest {
        file_id: file_id.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/icon/complete"),
        Some(&body),
        Some(access_token),
    )
}

pub fn create_poll(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    question: &str,
    options: &[String],
    duration_seconds: Option<i64>,
) -> Result<discord_core::messages::PollSummary, String> {
    let request = discord_core::messages::CreatePollRequest {
        question: question.to_string(),
        options: options.to_vec(),
        duration_seconds,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/polls"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_polls(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<discord_core::messages::PollSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/polls"),
        None,
        Some(access_token),
    )
}

pub fn vote_poll(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    poll_id: &str,
    option_id: &str,
) -> Result<discord_core::messages::PollSummary, String> {
    let request = discord_core::messages::VotePollRequest {
        option_id: option_id.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/polls/{poll_id}/vote"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_poll(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    poll_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/polls/{poll_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn pin_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
    kind: &str,
) -> Result<discord_core::servers::PinnedMessageSummary, String> {
    let request = discord_core::servers::PinMessageRequest {
        message_id: message_id.to_string(),
        kind: kind.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/pins"),
        Some(&body),
        Some(access_token),
    )
}

pub fn unpin_message(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/pins/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_pinned_messages(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<discord_core::servers::PinnedMessageSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/pins"),
        None,
        Some(access_token),
    )
}

pub fn list_encrypted_channel_messages(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    limit: u32,
    before_ms: Option<i64>,
) -> Result<Vec<discord_core::servers::EncryptedChannelMessageSummary>, String> {
    let mut path =
        format!("/servers/{server_id}/channels/{channel_id}/encrypted-messages?limit={limit}");
    if let Some(before_ms) = before_ms {
        path.push_str(&format!("&before={before_ms}"));
    }
    request_json(base_url, "GET", &path, None, Some(access_token))
}

pub fn presign_attachment(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    filename: &str,
    content_type: &str,
    size_bytes: i64,
) -> Result<discord_core::servers::PresignAttachmentResponse, String> {
    let request = discord_core::servers::PresignAttachmentRequest {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        size_bytes,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/attachments/presign"),
        Some(&body),
        Some(access_token),
    )
}

pub fn complete_attachment(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    file_id: &str,
    checksum_sha256: Option<&str>,
) -> Result<discord_core::servers::AttachmentSummary, String> {
    let request = discord_core::servers::CompleteAttachmentRequest {
        checksum_sha256: checksum_sha256.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/attachments/{file_id}/complete"),
        Some(&body),
        Some(access_token),
    )
}

pub fn presign_direct_attachment(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    filename: &str,
    content_type: &str,
    size_bytes: i64,
) -> Result<discord_core::servers::PresignAttachmentResponse, String> {
    let request = discord_core::servers::PresignAttachmentRequest {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        size_bytes,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/attachments/presign"),
        Some(&body),
        Some(access_token),
    )
}

pub fn complete_direct_attachment(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
    file_id: &str,
    checksum_sha256: Option<&str>,
) -> Result<discord_core::servers::AttachmentSummary, String> {
    let request = discord_core::servers::CompleteAttachmentRequest {
        checksum_sha256: checksum_sha256.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/attachments/{file_id}/complete"),
        Some(&body),
        Some(access_token),
    )
}

pub fn presign_group_attachment(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    filename: &str,
    content_type: &str,
    size_bytes: i64,
) -> Result<discord_core::servers::PresignAttachmentResponse, String> {
    let request = discord_core::servers::PresignAttachmentRequest {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        size_bytes,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/attachments/presign"),
        Some(&body),
        Some(access_token),
    )
}

pub fn complete_group_attachment(
    base_url: &str,
    access_token: &str,
    group_id: &str,
    file_id: &str,
    checksum_sha256: Option<&str>,
) -> Result<discord_core::servers::AttachmentSummary, String> {
    let request = discord_core::servers::CompleteAttachmentRequest {
        checksum_sha256: checksum_sha256.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/attachments/{file_id}/complete"),
        Some(&body),
        Some(access_token),
    )
}

/// Uploads bytes directly to a presigned HTTP URL (local Garage in dev).
pub fn upload_presigned(url: &str, content_type: &str, bytes: &[u8]) -> Result<(), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "only http:// upload URLs are supported for now".to_string())?;
    let (authority, path) = rest
        .split_once('/')
        .ok_or_else(|| "invalid upload url".to_string())?;
    let mut stream = TcpStream::connect(authority).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| error.to_string())?;
    let request = format!(
        "PUT /{path} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    stream
        .write_all(request.as_bytes())
        .and_then(|_| stream.write_all(bytes))
        .map_err(|error| error.to_string())?;

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|error| error.to_string())?;
    let status: u16 = response
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| "malformed upload response".to_string())?;
    if !(200..300).contains(&status) {
        return Err(format!("upload failed with status {status}"));
    }
    Ok(())
}

pub fn download_url(
    base_url: &str,
    access_token: &str,
    file_id: &str,
) -> Result<discord_core::servers::DownloadUrlResponse, String> {
    request_json(
        base_url,
        "GET",
        &format!("/files/{file_id}/download-url"),
        None,
        Some(access_token),
    )
}

/// Downloads bytes from a presigned HTTP GET URL (local Garage in dev).
pub fn download_bytes(url: &str) -> Result<Vec<u8>, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "only http:// download URLs are supported for now".to_string())?;
    let (authority, path) = rest
        .split_once('/')
        .ok_or_else(|| "invalid download url".to_string())?;
    let mut stream = TcpStream::connect(authority).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| error.to_string())?;
    let request = format!("GET /{path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| error.to_string())?;

    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| error.to_string())?;
    let header_end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| "malformed download response".to_string())?;
    let headers = String::from_utf8_lossy(&response[..header_end]).into_owned();
    let status: u16 = headers
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| "malformed download response".to_string())?;
    if !(200..300).contains(&status) {
        return Err(format!("download failed with status {status}"));
    }
    let body = &response[header_end + 4..];
    if headers
        .to_lowercase()
        .contains("transfer-encoding: chunked")
    {
        return decode_chunked(body);
    }
    Ok(body.to_vec())
}

fn decode_chunked(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut rest = data;
    loop {
        let line_end = rest
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or_else(|| "malformed chunked body".to_string())?;
        let size_str = String::from_utf8_lossy(&rest[..line_end]).into_owned();
        let size = usize::from_str_radix(size_str.trim(), 16)
            .map_err(|_| "malformed chunk size".to_string())?;
        if size == 0 {
            break;
        }
        let start = line_end + 2;
        let end = start + size;
        if end > rest.len() {
            return Err("truncated chunked body".to_string());
        }
        out.extend_from_slice(&rest[start..end]);
        rest = &rest[end..];
        if rest.starts_with(b"\r\n") {
            rest = &rest[2..];
        }
    }
    Ok(out)
}

pub fn list_read_positions(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<discord_core::read_positions::ReadPositionSummary>, String> {
    request_json(base_url, "GET", "/read-positions", None, Some(access_token))
}

pub fn mark_read(
    base_url: &str,
    access_token: &str,
    context_kind: &str,
    context_id: &str,
    last_read_at_ms: i64,
) -> Result<discord_core::read_positions::ReadPositionSummary, String> {
    let request = discord_core::read_positions::MarkReadRequest {
        context_kind: context_kind.to_string(),
        context_id: context_id.to_string(),
        last_read_at_ms,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/read-positions",
        Some(&body),
        Some(access_token),
    )
}

pub fn list_unread_counters(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<discord_core::read_positions::UnreadCountSummary>, String> {
    request_json(
        base_url,
        "GET",
        "/unread-counters",
        None,
        Some(access_token),
    )
}

pub fn add_reaction(
    base_url: &str,
    access_token: &str,
    context_kind: &str,
    context_id: &str,
    message_id: &str,
    emoji: &str,
) -> Result<discord_core::reactions::ReactionSummary, String> {
    let request = discord_core::reactions::AddReactionRequest {
        context_kind: context_kind.to_string(),
        context_id: context_id.to_string(),
        message_id: message_id.to_string(),
        emoji: emoji.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/reactions",
        Some(&body),
        Some(access_token),
    )
}

pub fn remove_reaction(
    base_url: &str,
    access_token: &str,
    context_kind: &str,
    context_id: &str,
    message_id: &str,
    emoji: &str,
) -> Result<(), String> {
    let request = discord_core::reactions::AddReactionRequest {
        context_kind: context_kind.to_string(),
        context_id: context_id.to_string(),
        message_id: message_id.to_string(),
        emoji: emoji.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        "/reactions",
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_reactions(
    base_url: &str,
    access_token: &str,
    context_kind: &str,
    context_id: &str,
) -> Result<Vec<discord_core::reactions::ReactionSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/reactions?context_kind={context_kind}&context_id={context_id}"),
        None,
        Some(access_token),
    )
}

pub fn create_category(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    name: &str,
) -> Result<discord_core::servers::CategorySummary, String> {
    let request = discord_core::servers::CreateCategoryRequest {
        name: name.to_string(),
        position: None,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/categories"),
        Some(&body),
        Some(access_token),
    )
}

pub fn ban_member(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    user_id: &str,
    reason: &str,
) -> Result<(), String> {
    let request = discord_core::servers::BanMemberRequest {
        reason: reason.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/servers/{server_id}/members/{user_id}/ban"),
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn unban_member(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    user_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/bans/{user_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_bans(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<discord_core::servers::BanEntrySummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/bans"),
        None,
        Some(access_token),
    )
}

pub fn list_audit_entries(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<discord_core::servers::AuditEntrySummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/audit"),
        None,
        Some(access_token),
    )
}

pub fn list_categories(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<discord_core::servers::CategorySummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/categories"),
        None,
        Some(access_token),
    )
}

pub fn update_category(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    category_id: &str,
    name: &str,
) -> Result<discord_core::servers::CategorySummary, String> {
    let request = discord_core::servers::UpdateCategoryRequest {
        name: Some(name.to_string()),
        position: None,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/categories/{category_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_category(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    category_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/categories/{category_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn assign_channel_category(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    category_id: Option<&str>,
) -> Result<discord_core::servers::ChannelSummary, String> {
    let request = discord_core::servers::AssignCategoryRequest {
        category_id: category_id.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/category"),
        Some(&body),
        Some(access_token),
    )
}

pub fn add_channel_member(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    user_id: &str,
) -> Result<(), String> {
    let request = discord_core::servers::AddChannelMemberRequest {
        user_id: user_id.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/members"),
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_accessible_channel_members(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<MemberSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/accessible-members"),
        None,
        Some(access_token),
    )
}

pub fn list_channel_members(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<MemberSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/members"),
        None,
        Some(access_token),
    )
}

pub fn remove_channel_member(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    user_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/members/{user_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn save_message(
    base_url: &str,
    access_token: &str,
    kind: &str,
    context_id: &str,
    message_id: &str,
) -> Result<discord_core::messages::SavedMessageSummary, String> {
    let request = discord_core::messages::SaveMessageRequest {
        kind: kind.to_string(),
        context_id: context_id.to_string(),
        message_id: message_id.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        "/saved-messages",
        Some(&body),
        Some(access_token),
    )
}

pub fn list_saved_messages(
    base_url: &str,
    access_token: &str,
) -> Result<Vec<discord_core::messages::SavedMessageSummary>, String> {
    request_json(base_url, "GET", "/saved-messages", None, Some(access_token))
}

pub fn remove_saved_message(
    base_url: &str,
    access_token: &str,
    kind: &str,
    context_id: &str,
    message_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/saved-messages/{kind}/{context_id}/{message_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn create_webhook(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    name: &str,
) -> Result<discord_core::messages::CreatedWebhookSummary, String> {
    let request = discord_core::messages::CreateWebhookRequest {
        name: name.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/webhooks"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_webhooks(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<discord_core::messages::WebhookSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/webhooks"),
        None,
        Some(access_token),
    )
}

pub fn delete_webhook(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    webhook_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/webhooks/{webhook_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_roles(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<Vec<discord_core::servers::RoleSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/roles"),
        None,
        Some(access_token),
    )
}

pub fn create_role(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    name: &str,
    permissions: i64,
    color: Option<u32>,
) -> Result<discord_core::servers::RoleSummary, String> {
    let request = discord_core::servers::CreateRoleRequest {
        name: name.to_string(),
        permissions,
        position: None,
        color,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/roles"),
        Some(&body),
        Some(access_token),
    )
}

pub fn update_role(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    role_id: &str,
    name: &str,
    permissions: i64,
) -> Result<discord_core::servers::RoleSummary, String> {
    let request = discord_core::servers::UpdateRoleRequest {
        color: None,
        name: Some(name.to_string()),
        permissions: Some(permissions),
        position: None,
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "PATCH",
        &format!("/servers/{server_id}/roles/{role_id}"),
        Some(&body),
        Some(access_token),
    )
}

pub fn delete_role(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    role_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/roles/{role_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn assign_role(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    user_id: &str,
    role_id: &str,
) -> Result<(), String> {
    let request = discord_core::servers::AssignRoleRequest {
        role_id: role_id.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/servers/{server_id}/members/{user_id}/roles"),
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn remove_role_from_member(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    user_id: &str,
    role_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/members/{user_id}/roles/{role_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn revoke_channel_role(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    role_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "DELETE",
        &format!("/servers/{server_id}/channels/{channel_id}/roles/{role_id}"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn assign_forum_tag(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    forum_id: &str,
    topic_id: &str,
    tag_id: &str,
) -> Result<(), String> {
    let request = discord_core::servers::AssignTagRequest {
        tag_id: tag_id.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{forum_id}/topics/{topic_id}/tags"),
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn grant_channel_role(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    role_id: &str,
) -> Result<(), String> {
    let request = discord_core::servers::AssignRoleRequest {
        role_id: role_id.to_string(),
    };
    let body = to_json(&request)?;
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/roles"),
        Some(&body),
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn create_thread(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
    title: &str,
    root_message_id: Option<&str>,
) -> Result<discord_core::servers::ChannelSummary, String> {
    let request = discord_core::servers::CreateThreadRequest {
        title: title.to_string(),
        root_message_id: root_message_id.map(str::to_string),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/threads"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_threads(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<discord_core::servers::ChannelSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/threads"),
        None,
        Some(access_token),
    )
}

pub fn create_forum_tag(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    forum_id: &str,
    name: &str,
) -> Result<discord_core::servers::ForumTagSummary, String> {
    let request = discord_core::servers::CreateForumTagRequest {
        name: name.to_string(),
    };
    let body = to_json(&request)?;
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{forum_id}/tags"),
        Some(&body),
        Some(access_token),
    )
}

pub fn list_forum_topics(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    forum_id: &str,
) -> Result<Vec<discord_core::servers::ForumTopicSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{forum_id}/topics"),
        None,
        Some(access_token),
    )
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::new();
    for ch in value.chars() {
        match ch {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => encoded.push(ch),
            _ => {
                for byte in ch.to_string().as_bytes() {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }
    encoded
}

pub fn backfill_search_index(
    base_url: &str,
    access_token: &str,
    server_id: &str,
) -> Result<discord_core::search::SearchBackfillSummary, String> {
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/search/backfill"),
        None,
        Some(access_token),
    )
}

pub fn search_server(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    query: &str,
    limit: i64,
) -> Result<Vec<discord_core::search::SearchHitSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!(
            "/servers/{server_id}/search?q={}&limit={limit}",
            percent_encode(query)
        ),
        None,
        Some(access_token),
    )
}

pub fn join_dm_call(
    base_url: &str,
    access_token: &str,
    conversation_id: &str,
) -> Result<discord_core::voice::JoinVoiceResponse, String> {
    request_json(
        base_url,
        "POST",
        &format!("/conversations/direct/{conversation_id}/voice/token"),
        None,
        Some(access_token),
    )
}

pub fn join_group_call(
    base_url: &str,
    access_token: &str,
    group_id: &str,
) -> Result<discord_core::voice::JoinVoiceResponse, String> {
    request_json(
        base_url,
        "POST",
        &format!("/groups/{group_id}/voice/token"),
        None,
        Some(access_token),
    )
}

pub fn join_voice_channel(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<discord_core::voice::JoinVoiceResponse, String> {
    request_json(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/voice/join"),
        None,
        Some(access_token),
    )
}

pub fn leave_voice_channel(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<(), String> {
    let (status, response) = request_raw(
        base_url,
        "POST",
        &format!("/servers/{server_id}/channels/{channel_id}/voice/leave"),
        None,
        Some(access_token),
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response}"));
    }
    Ok(())
}

pub fn list_voice_participants(
    base_url: &str,
    access_token: &str,
    server_id: &str,
    channel_id: &str,
) -> Result<Vec<discord_core::voice::VoiceParticipantSummary>, String> {
    request_json(
        base_url,
        "GET",
        &format!("/servers/{server_id}/channels/{channel_id}/voice/participants"),
        None,
        Some(access_token),
    )
}

fn request_json<T>(
    base_url: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
    access_token: Option<&str>,
) -> Result<T, String>
where
    T: serde::de::DeserializeOwned,
{
    let (status, response_body) = request_raw(base_url, method, path, body, access_token)?;
    if !(200..300).contains(&status) {
        return Err(format!("{status}: {response_body}"));
    }
    serde_json::from_str(&response_body)
        .map_err(|error| format!("invalid server response: {error}"))
}

fn request_raw(
    base_url: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
    access_token: Option<&str>,
) -> Result<(u16, String), String> {
    let (authority, prefix) = parse_base_url(base_url)?;
    let body_text = body.unwrap_or_default().to_string();
    let address = authority
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or_else(|| "server address did not resolve".to_string())?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| format!("connect to server: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| error.to_string())?;

    let mut request = format!(
        "{method} {prefix}{path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\nAccept: application/json\r\n"
    );
    if let Some(token) = access_token {
        request.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    if body.is_some() {
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body_text.len()
        ));
    }
    request.push_str("\r\n");
    request.push_str(&body_text);
    stream
        .write_all(request.as_bytes())
        .map_err(|error| error.to_string())?;

    let mut raw = String::new();
    stream
        .read_to_string(&mut raw)
        .map_err(|error| error.to_string())?;
    let (head, response_body) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed server response".to_string())?;
    let status_line = head.lines().next().unwrap_or_default();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| "malformed server response".to_string())?;

    Ok((status, response_body.to_string()))
}

fn parse_base_url(base_url: &str) -> Result<(String, String), String> {
    let rest = base_url
        .strip_prefix("http://")
        .ok_or_else(|| "only http:// server URLs are supported for now".to_string())?;
    let rest = rest.trim_end_matches('/');
    match rest.find('/') {
        Some(index) => Ok((rest[..index].to_string(), rest[index..].to_string())),
        None => Ok((rest.to_string(), String::new())),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        add_channel_member, add_reaction, assign_channel_category, assign_forum_tag,
        backfill_search_index, ban_member, close_direct_conversation, close_group,
        complete_attachment, create_category, create_channel, create_group, create_role,
        create_server, create_webhook, delete_message, delete_webhook, download_url, edit_message,
        join_dm_call, join_group_call, join_voice_channel, list_accessible_channel_members,
        list_audit_entries, list_bans, list_categories, list_channel_members,
        list_direct_conversations, list_encrypted_channel_messages, list_group_messages,
        list_group_pins, list_messages, list_pending_channel_welcomes, list_reactions, list_roles,
        list_saved_messages, list_server_members, list_threads, list_unread_counters,
        list_user_devices, list_voice_participants, list_webhooks, login, mark_read,
        percent_encode, pin_direct_message, presign_attachment, presign_direct_attachment,
        remove_channel_member, remove_role_from_member, remove_saved_message, rename_group,
        revoke_channel_role, save_message, search_server, search_users,
        send_encrypted_channel_message, send_group_message, send_message, set_channel_lock,
        set_member_timeout, set_slowmode, store_channel_welcome, unban_member,
    };
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn spawn_one_shot_server(status: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 4096];
                let _ = stream.read(&mut buffer);
                let response = format!(
                    "HTTP/1.0 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn login_parses_token_pair_and_user() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"access_token":"a","refresh_token":"r","token_type":"Bearer","expires_in":900,"user":{"id":"1","email":"alice@example.com","username":"alice","display_name":"Alice"}}"#,
        );

        let response = login(&base, "alice@example.com", "password123").unwrap();

        assert_eq!(response.access_token, "a");
        assert_eq!(response.refresh_token, "r");
        assert_eq!(response.user.username, "alice");
    }

    #[test]
    fn create_server_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"srv1","name":"My community","encryption_mode":"encrypted","owner_id":"user1","role":"owner"}"#,
        );

        let created = create_server(&base, "token", "My community", Some("encrypted")).unwrap();

        assert_eq!(created.id, "srv1");
        assert_eq!(created.encryption_mode, "encrypted");
        assert_eq!(created.role, "owner");
    }

    #[test]
    fn create_channel_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"chan1","server_id":"srv1","name":"general","kind":"text","position":0}"#,
        );

        let created = create_channel(&base, "token", "srv1", "general").unwrap();

        assert_eq!(created.id, "chan1");
        assert_eq!(created.name, "general");
        assert_eq!(created.position, 0);
    }

    #[test]
    fn send_message_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"msg1","channel_id":"chan1","author_id":"user1","body":"hello","created_at_ms":123,"edited_at_ms":null}"#,
        );

        let sent = send_message(&base, "token", "srv1", "chan1", "hello").unwrap();

        assert_eq!(sent.id, "msg1");
        assert_eq!(sent.body, "hello");
        assert_eq!(sent.created_at_ms, 123);
    }

    #[test]
    fn list_messages_parses_newest_first_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"msg2","channel_id":"chan1","author_id":"user1","body":"second","created_at_ms":200,"edited_at_ms":null},{"id":"msg1","channel_id":"chan1","author_id":"user1","body":"first","created_at_ms":100,"edited_at_ms":null}]"#,
        );

        let messages = list_messages(&base, "token", "srv1", "chan1", 50, None).unwrap();

        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].body, "second");
    }

    #[test]
    fn edit_message_parses_the_updated_summary() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"id":"msg1","channel_id":"chan1","author_id":"user1","body":"edited","created_at_ms":123,"edited_at_ms":456}"#,
        );

        let edited = edit_message(&base, "token", "srv1", "chan1", "msg1", "edited").unwrap();

        assert_eq!(edited.body, "edited");
        assert_eq!(edited.edited_at_ms, Some(456));
    }

    #[test]
    fn create_group_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"grp1","name":"Weekend crew","created_by":"user1","participant_count":2}"#,
        );

        let created = create_group(&base, "token", "Weekend crew", &["user2".to_string()]).unwrap();

        assert_eq!(created.id, "grp1");
        assert_eq!(created.participant_count, 2);
    }

    #[test]
    fn rename_group_parses_the_summary() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"id":"grp1","name":"Renamed crew","created_by":"user1","participant_count":3}"#,
        );

        let renamed = rename_group(&base, "token", "grp1", "Renamed crew").unwrap();

        assert_eq!(renamed.id, "grp1");
        assert_eq!(renamed.name, "Renamed crew");
        assert_eq!(renamed.participant_count, 3);
    }

    #[test]
    fn list_saved_messages_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"kind":"channel","context_id":"chan1","message_id":"msg1","created_at_ms":42}]"#,
        );

        let saved = list_saved_messages(&base, "token").unwrap();

        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].kind, "channel");
        assert_eq!(saved[0].message_id, "msg1");
    }

    #[test]
    fn save_message_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"kind":"direct","context_id":"conv1","message_id":"msg9","created_at_ms":7}"#,
        );

        let saved = save_message(&base, "token", "direct", "conv1", "msg9").unwrap();

        assert_eq!(saved.kind, "direct");
        assert_eq!(saved.message_id, "msg9");
        assert_eq!(saved.created_at_ms, 7);
    }

    #[test]
    fn remove_saved_message_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        remove_saved_message(&base, "token", "group", "grp1", "msg3").unwrap();
    }

    #[test]
    fn remove_role_from_member_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        remove_role_from_member(&base, "token", "srv1", "user1", "role1").unwrap();
    }

    #[test]
    fn revoke_channel_role_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        revoke_channel_role(&base, "token", "srv1", "chan1", "role1").unwrap();
    }

    #[test]
    fn assign_forum_tag_succeeds_on_created() {
        let base = spawn_one_shot_server("201 Created", "");

        assign_forum_tag(&base, "token", "srv1", "forum1", "topic1", "tag1").unwrap();
    }

    #[test]
    fn pin_direct_message_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"message_id":"msg1","kind":"direct","pinned_by":"u1","pinned_by_display_name":"Amy","pinned_at_ms":5,"author_id":"u1","author_display_name":"Amy","ciphertext_b64":"Y2lwaGVy","message_created_at_ms":4}"#,
        );

        let pin = pin_direct_message(&base, "token", "conv1", "msg1").unwrap();

        assert_eq!(pin.kind, "direct");
        assert_eq!(pin.ciphertext_b64.as_deref(), Some("Y2lwaGVy"));
    }

    #[test]
    fn list_group_pins_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"message_id":"msg2","kind":"group","pinned_by":"u2","pinned_by_display_name":"Ben","pinned_at_ms":6,"author_id":"u2","author_display_name":"Ben","ciphertext_b64":"Z3JvdXA=","message_created_at_ms":5}]"#,
        );

        let pins = list_group_pins(&base, "token", "grp1").unwrap();

        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].kind, "group");
    }

    #[test]
    fn create_webhook_parses_the_token() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"hook1","channel_id":"chan1","name":"CI bot","created_at_ms":7,"token":"abc123"}"#,
        );

        let created = create_webhook(&base, "token", "srv1", "chan1", "CI bot").unwrap();

        assert_eq!(created.id, "hook1");
        assert_eq!(created.token, "abc123");
    }

    #[test]
    fn list_webhooks_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"hook1","channel_id":"chan1","name":"CI bot","created_at_ms":7}]"#,
        );

        let hooks = list_webhooks(&base, "token", "srv1", "chan1").unwrap();

        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].name, "CI bot");
    }

    #[test]
    fn list_audit_entries_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"a1","actor_id":"u1","actor_username":"alice","actor_display_name":"Alice","action":"channel.locked","target":"chan1","created_at_ms":42}]"#,
        );

        let entries = list_audit_entries(&base, "token", "srv1").unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].action, "channel.locked");
        assert_eq!(entries[0].actor_username, "alice");
    }

    #[test]
    fn join_dm_call_parses_the_response() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"livekit_url":"ws://127.0.0.1:7880","token":"aaa.bbb.ccc","room_name":"dm-conv1"}"#,
        );

        let joined = join_dm_call(&base, "token", "conv1").unwrap();

        assert_eq!(joined.room_name, "dm-conv1");
        assert_eq!(joined.token, "aaa.bbb.ccc");
    }

    #[test]
    fn list_bans_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"user_id":"u9","username":"gwen","display_name":"Gwen","reason":"spam","banned_by":"u1","created_at_ms":42}]"#,
        );

        let bans = list_bans(&base, "token", "srv1").unwrap();

        assert_eq!(bans.len(), 1);
        assert_eq!(bans[0].username, "gwen");
        assert_eq!(bans[0].reason, "spam");
    }

    #[test]
    fn set_member_timeout_parses_until() {
        let base = spawn_one_shot_server("200 OK", r#"{"timeout_until_ms":12345}"#);

        let until = set_member_timeout(&base, "token", "srv1", "user1", 600).unwrap();

        assert_eq!(until, Some(12345));
    }

    #[test]
    fn set_channel_lock_parses_the_applied_value() {
        let base = spawn_one_shot_server("200 OK", r#"{"channel_id":"chan1","locked":true}"#);

        let locked = set_channel_lock(&base, "token", "srv1", "chan1", true).unwrap();

        assert!(locked);
    }

    #[test]
    fn set_slowmode_parses_the_applied_value() {
        let base =
            spawn_one_shot_server("200 OK", r#"{"channel_id":"chan1","slowmode_seconds":30}"#);

        let seconds = set_slowmode(&base, "token", "srv1", "chan1", 30).unwrap();

        assert_eq!(seconds, 30);
    }

    #[test]
    fn delete_message_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        delete_message(&base, "token", "srv1", "chan1", "msg1").unwrap();
    }

    #[test]
    fn close_direct_conversation_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        close_direct_conversation(&base, "token", "conv1").unwrap();
    }

    #[test]
    fn close_group_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        close_group(&base, "token", "grp1").unwrap();
    }

    #[test]
    fn remove_channel_member_succeeds_on_no_content() {
        let base = spawn_one_shot_server("204 No Content", "");

        remove_channel_member(&base, "token", "srv1", "chan1", "user1").unwrap();
    }

    #[test]
    fn search_users_parses_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"user2","email":"ben@example.com","username":"ben","display_name":"Ben"}]"#,
        );

        let results = search_users(&base, "token", "ben").unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].username, "ben");
    }

    #[test]
    fn list_user_devices_parses_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"dev1","user_id":"user2","name":"Desktop","signing_public_key":"s","encryption_public_key":"e","revoked":false}]"#,
        );

        let devices = list_user_devices(&base, "token", "user2").unwrap();

        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].name, "Desktop");
    }

    #[test]
    fn list_direct_conversations_parses_items() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"conversation_id":"conv1","peer_user_id":"user2","peer_username":"ben","peer_display_name":"Ben"}]"#,
        );

        let conversations = list_direct_conversations(&base, "token").unwrap();

        assert_eq!(conversations[0].peer_username, "ben");
    }

    #[test]
    fn send_group_message_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"gmsg1","conversation_id":"grp1","sender_user_id":"user1","ciphertext_b64":"Y2lwaGVy","created_at_ms":123}"#,
        );

        let sent = send_group_message(&base, "token", "grp1", b"cipher").unwrap();

        assert_eq!(sent.id, "gmsg1");
        assert_eq!(sent.ciphertext_b64, "Y2lwaGVy");
        assert_eq!(sent.created_at_ms, 123);
    }

    #[test]
    fn list_group_messages_parses_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"gmsg1","conversation_id":"grp1","sender_user_id":"user1","ciphertext_b64":"Y2lwaGVy","created_at_ms":123}]"#,
        );

        let messages = list_group_messages(&base, "token", "grp1", 50, None).unwrap();

        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].conversation_id, "grp1");
    }

    #[test]
    fn store_channel_welcome_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"wel1","channel_id":"chan1","sender_user_id":"user1","welcome_b64":"d2VsY29tZQ==","commit_b64":"Y29tbWl0"}"#,
        );

        let stored = store_channel_welcome(
            &base, "token", "srv1", "chan1", "user2", b"welcome", b"commit",
        )
        .unwrap();

        assert_eq!(stored.id, "wel1");
        assert_eq!(stored.channel_id, "chan1");
    }

    #[test]
    fn list_pending_channel_welcomes_parses_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"wel1","channel_id":"chan1","sender_user_id":"user1","welcome_b64":"d2VsY29tZQ==","commit_b64":"Y29tbWl0"}]"#,
        );

        let pending = list_pending_channel_welcomes(&base, "token").unwrap();

        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].channel_id, "chan1");
    }

    #[test]
    fn list_server_members_parses_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"user_id":"user1","username":"amy","display_name":"Amy","role":"owner"}]"#,
        );

        let members = list_server_members(&base, "token", "srv1").unwrap();

        assert_eq!(members[0].username, "amy");
    }

    #[test]
    fn send_encrypted_channel_message_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"emsg1","channel_id":"chan1","sender_user_id":"user1","ciphertext_b64":"Y2lwaGVy","created_at_ms":123}"#,
        );

        let sent =
            send_encrypted_channel_message(&base, "token", "srv1", "chan1", b"cipher").unwrap();

        assert_eq!(sent.id, "emsg1");
        assert_eq!(sent.ciphertext_b64, "Y2lwaGVy");
    }

    #[test]
    fn list_encrypted_channel_messages_parses_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"emsg1","channel_id":"chan1","sender_user_id":"user1","ciphertext_b64":"Y2lwaGVy","created_at_ms":123}]"#,
        );

        let messages =
            list_encrypted_channel_messages(&base, "token", "srv1", "chan1", 50, None).unwrap();

        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].channel_id, "chan1");
    }

    #[test]
    fn presign_attachment_parses_the_response() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"file_id":"file1","upload_url":"http://127.0.0.1:3900/attachments/uploads/file1/photo.png?X-Amz-Signature=abc","object_key":"uploads/file1/photo.png","expires_in":900}"#,
        );

        let presigned = presign_attachment(
            &base,
            "token",
            "srv1",
            "chan1",
            "photo.png",
            "image/png",
            11,
        )
        .unwrap();

        assert_eq!(presigned.file_id, "file1");
        assert!(presigned.upload_url.contains("X-Amz-Signature=abc"));
    }

    #[test]
    fn presign_direct_attachment_parses_the_response() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"file_id":"file1","upload_url":"http://127.0.0.1:3900/x?X-Amz-Signature=abc","object_key":"uploads/file1/secret.bin","expires_in":900}"#,
        );

        let presigned = presign_direct_attachment(
            &base,
            "token",
            "conv1",
            "secret.bin",
            "application/octet-stream",
            42,
        )
        .unwrap();

        assert_eq!(presigned.file_id, "file1");
        assert_eq!(presigned.object_key, "uploads/file1/secret.bin");
    }

    #[test]
    fn unread_counters_parse_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"context_kind":"channel","context_id":"chan1","unread_count":3},{"context_kind":"direct","context_id":"conv1","unread_count":0}]"#,
        );

        let counters = list_unread_counters(&base, "token").unwrap();

        assert_eq!(counters.len(), 2);
        assert_eq!(counters[0].unread_count, 3);
        assert_eq!(counters[1].context_kind, "direct");
    }

    #[test]
    fn mark_read_parses_the_position() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"context_kind":"channel","context_id":"chan1","last_read_at_ms":123}"#,
        );

        let position = mark_read(&base, "token", "channel", "chan1", 123).unwrap();

        assert_eq!(position.last_read_at_ms, 123);
    }

    #[test]
    fn reactions_parse_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"user_id":"user1","message_id":"msg1","emoji":"👍"}]"#,
        );

        let reactions = list_reactions(&base, "token", "channel", "chan1").unwrap();

        assert_eq!(reactions.len(), 1);
        assert_eq!(reactions[0].emoji, "👍");
    }

    #[test]
    fn add_reaction_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"user_id":"user1","message_id":"msg1","emoji":"❤️"}"#,
        );

        let reaction = add_reaction(&base, "token", "channel", "chan1", "msg1", "❤️").unwrap();

        assert_eq!(reaction.emoji, "❤️");
        assert_eq!(reaction.message_id, "msg1");
    }

    #[test]
    fn create_category_parses_the_summary() {
        let base = spawn_one_shot_server(
            "201 Created",
            r#"{"id":"cat1","server_id":"srv1","name":"Text channels","position":0}"#,
        );

        let created = create_category(&base, "token", "srv1", "Text channels").unwrap();

        assert_eq!(created.id, "cat1");
        assert_eq!(created.name, "Text channels");
    }

    #[test]
    fn list_categories_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"cat1","server_id":"srv1","name":"Text channels","position":0}]"#,
        );

        let categories = list_categories(&base, "token", "srv1").unwrap();

        assert_eq!(categories.len(), 1);
        assert_eq!(categories[0].position, 0);
    }

    #[test]
    fn list_channel_members_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"user_id":"user1","username":"olga","display_name":"Olga","role":"owner"}]"#,
        );

        let members = list_channel_members(&base, "token", "srv1", "chan1").unwrap();

        assert_eq!(members.len(), 1);
        assert_eq!(members[0].username, "olga");
    }

    #[test]
    fn list_accessible_channel_members_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"user_id":"user1","username":"olga","display_name":"Olga","role":"owner"}]"#,
        );

        let members = list_accessible_channel_members(&base, "token", "srv1", "chan1").unwrap();

        assert_eq!(members.len(), 1);
        assert_eq!(members[0].user_id, "user1");
    }

    #[test]
    fn list_roles_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"role1","server_id":"srv1","name":"Member","permissions":3,"position":0,"is_default":true}]"#,
        );

        let roles = list_roles(&base, "token", "srv1").unwrap();

        assert_eq!(roles.len(), 1);
        assert_eq!(roles[0].permissions, 3);
        assert!(roles[0].is_default);
    }

    #[test]
    fn list_threads_parses_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"id":"thread1","server_id":"srv1","name":"Off-topic","kind":"thread","position":1,"category_id":null,"is_private":false,"parent_id":"chan1","thread_root_message_id":null}]"#,
        );

        let threads = list_threads(&base, "token", "srv1", "chan1").unwrap();

        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].kind, "thread");
        assert_eq!(threads[0].parent_id.as_deref(), Some("chan1"));
    }

    #[test]
    fn search_server_parses_the_hits() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"message_id":"msg1","channel_id":"chan1","author_id":"user1","body":"deploy the rust binary","created_at_ms":42}]"#,
        );

        let hits = search_server(&base, "token", "srv1", "rust binary", 10).unwrap();

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].body, "deploy the rust binary");
    }

    #[test]
    fn backfill_search_index_parses_the_count() {
        let base = spawn_one_shot_server("200 OK", r#"{"indexed":42}"#);

        let summary = backfill_search_index(&base, "token", "srv1").unwrap();

        assert_eq!(summary.indexed, 42);
    }

    #[test]
    fn join_voice_parses_the_response() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"livekit_url":"ws://127.0.0.1:7880","token":"aaa.bbb.ccc","room_name":"server-srv1-channel-chan1"}"#,
        );

        let joined = join_voice_channel(&base, "token", "srv1", "chan1").unwrap();

        assert_eq!(joined.room_name, "server-srv1-channel-chan1");
        assert_eq!(joined.token.split('.').count(), 3);
    }

    #[test]
    fn voice_participants_parse_the_summaries() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"[{"user_id":"user1","username":"olga","display_name":"Olga"}]"#,
        );

        let participants = list_voice_participants(&base, "token", "srv1", "chan1").unwrap();

        assert_eq!(participants.len(), 1);
        assert_eq!(participants[0].username, "olga");
    }

    #[test]
    fn percent_encoding_escapes_query_separators() {
        assert_eq!(percent_encode("rust binary"), "rust%20binary");
        assert_eq!(percent_encode("a&b=c"), "a%26b%3Dc");
    }

    #[test]
    fn complete_attachment_parses_the_summary() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"id":"file1","bucket":"attachments","object_key":"uploads/file1/photo.png","content_type":"image/png","size_bytes":11,"context_kind":"channel","context_id":"chan1","message_id":null}"#,
        );

        let completed =
            complete_attachment(&base, "token", "srv1", "chan1", "file1", None).unwrap();

        assert_eq!(completed.size_bytes, Some(11));
        assert_eq!(completed.context_kind, "channel");
    }

    #[test]
    fn download_url_parses_the_response() {
        let base = spawn_one_shot_server(
            "200 OK",
            r#"{"download_url":"http://127.0.0.1:3900/attachments/uploads/file1/photo.png?X-Amz-Signature=abc","expires_in":900}"#,
        );

        let response = download_url(&base, "token", "file1").unwrap();

        assert!(response.download_url.contains("X-Amz-Signature=abc"));
        assert_eq!(response.expires_in, 900);
    }

    #[test]
    fn login_surfaces_server_errors() {
        let base = spawn_one_shot_server(
            "401 Unauthorized",
            r#"{"error":{"code":"invalid_credentials","message":"invalid email or password"}}"#,
        );

        let error = login(&base, "alice@example.com", "wrong-password").unwrap_err();

        assert!(error.contains("401"));
        assert!(error.contains("invalid_credentials"));
    }
}
