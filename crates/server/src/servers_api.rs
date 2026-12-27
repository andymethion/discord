use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::servers::{
    create_channel, create_invite, create_server, delete_channel, delete_server,
    get_server_with_role, join_server_by_invite, list_channel_commits, list_channels_for_member,
    list_members_for_member, list_pending_channel_welcomes, list_servers_for_user,
    mark_channel_welcome_consumed, rename_channel, rename_server, store_channel_commit,
    store_channel_welcome, ChannelRecord, EncryptionMode, ServerError, ServerRecord,
    ServerWithRole,
};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use discord_core::servers::{
    ChannelCommitSummary, ChannelSummary, ChannelWelcomeSummary, CreateChannelRequest,
    CreateInviteRequest, CreateServerRequest, InviteSummary, JoinServerRequest, MemberSummary,
    ServerSummary, StoreChannelCommitRequest, StoreChannelWelcomeRequest, UpdateChannelRequest,
    UpdateServerRequest,
};
use uuid::Uuid;

type ApiResult<T> = Result<T, (StatusCode, Json<ErrorBody>)>;

fn error(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
) -> (StatusCode, Json<ErrorBody>) {
    (
        status,
        Json(ErrorBody {
            error: ErrorDetail {
                code: code.to_string(),
                message: message.into(),
            },
        }),
    )
}

pub(crate) fn map_server_error(server_error: ServerError) -> (StatusCode, Json<ErrorBody>) {
    match server_error {
        ServerError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        ServerError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        ServerError::ServerNotFound
        | ServerError::ChannelNotFound
        | ServerError::MemberNotFound => error(StatusCode::NOT_FOUND, "not_found", "not found"),
        ServerError::InvalidInvite => error(
            StatusCode::BAD_REQUEST,
            "invalid_invite",
            "invalid or expired invitation",
        ),
        ServerError::InviteNotFound => {
            error(StatusCode::NOT_FOUND, "not_found", "invite not found")
        }
        ServerError::Store(store_error) => {
            tracing::error!(error = %store_error, "message store request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        ServerError::Database(db_error) => {
            tracing::error!(error = %db_error, "server request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

fn server_summary(server: &ServerWithRole) -> ServerSummary {
    ServerSummary {
        id: server.id.to_string(),
        name: server.name.clone(),
        encryption_mode: server.encryption_mode.clone(),
        owner_id: server.owner_id.to_string(),
        role: server.role.clone(),
        icon_file_id: server.icon_file_id.map(|id| id.to_string()),
    }
}

fn created_summary(record: &ServerRecord, role: &str) -> ServerSummary {
    ServerSummary {
        id: record.id.to_string(),
        name: record.name.clone(),
        encryption_mode: record.encryption_mode.clone(),
        owner_id: record.owner_id.to_string(),
        role: role.to_string(),
        icon_file_id: record.icon_file_id.map(|id| id.to_string()),
    }
}

async fn channel_summary_full(
    state: &AppState,
    channel: &ChannelRecord,
) -> ApiResult<ChannelSummary> {
    let seconds = crate::servers::slowmode_for_channel(&state.pool, channel.id)
        .await
        .map_err(map_server_error)?;
    let locked = crate::servers::is_channel_locked(&state.pool, channel.id)
        .await
        .map_err(map_server_error)?;
    Ok(channel_summary_with_slowmode(channel, seconds, locked))
}

fn channel_summary_with_slowmode(
    channel: &ChannelRecord,
    slowmode_seconds: i32,
    locked: bool,
) -> ChannelSummary {
    ChannelSummary {
        slowmode_seconds,
        locked,
        ..channel_summary(channel)
    }
}

fn channel_summary(channel: &ChannelRecord) -> ChannelSummary {
    ChannelSummary {
        id: channel.id.to_string(),
        server_id: channel.server_id.to_string(),
        name: channel.name.clone(),
        kind: channel.kind.clone(),
        position: channel.position,
        category_id: channel.category_id.map(|id| id.to_string()),
        is_private: channel.is_private,
        parent_id: channel.parent_id.map(|id| id.to_string()),
        thread_root_message_id: channel.thread_root_message_id.map(|id| id.to_string()),
        topic: channel.topic.clone(),
        slowmode_seconds: 0,
        locked: false,
    }
}

fn category_summary(
    category: &crate::servers::CategoryRecord,
) -> discord_core::servers::CategorySummary {
    discord_core::servers::CategorySummary {
        id: category.id.to_string(),
        server_id: category.server_id.to_string(),
        name: category.name.clone(),
        position: category.position,
    }
}

pub async fn create_server_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<CreateServerRequest>,
) -> ApiResult<impl IntoResponse> {
    let mode = match &request.encryption_mode {
        Some(value) => EncryptionMode::parse(value).map_err(map_server_error)?,
        None => EncryptionMode::default(),
    };
    let server = create_server(&state.pool, user.user_id, &request.name, mode)
        .await
        .map_err(map_server_error)?;
    Ok((StatusCode::CREATED, Json(created_summary(&server, "owner"))))
}

pub async fn presign_server_icon_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<discord_core::servers::PresignAttachmentRequest>,
) -> ApiResult<impl IntoResponse> {
    let membership = crate::servers::get_server_with_role(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    if membership.role != "owner" {
        return Err(error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "only the server owner can change the icon",
        ));
    }
    if request.size_bytes > 2_000_000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "icon size_bytes must be at most 2000000",
        ));
    }
    crate::attachments_api::presign_for_context(&state, user.user_id, "server", server_id, &request)
        .await
}

pub async fn complete_server_icon_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<discord_core::auth::CompleteAvatarRequest>,
) -> ApiResult<Json<ServerSummary>> {
    let file_id = Uuid::parse_str(&request.file_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "file_id must be a uuid",
        )
    })?;
    let record = crate::servers::set_server_icon(&state.pool, server_id, user.user_id, file_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(created_summary(&record, "owner")))
}

pub async fn rename_server_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<UpdateServerRequest>,
) -> ApiResult<impl IntoResponse> {
    let server = rename_server(&state.pool, server_id, user.user_id, &request.name)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "server.renamed",
        &server.name,
    )
    .await;
    Ok(Json(created_summary(&server, "owner")))
}

pub async fn delete_server_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    delete_server(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_channel_topic_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::SetChannelTopicRequest>,
) -> ApiResult<Json<ChannelSummary>> {
    let channel = crate::servers::set_channel_topic(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        &request.topic,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.topic",
        &channel_id.to_string(),
    )
    .await;
    Ok(Json(channel_summary_full(&state, &channel).await?))
}

pub async fn rename_channel_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<UpdateChannelRequest>,
) -> ApiResult<Json<ChannelSummary>> {
    let channel = rename_channel(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        &request.name,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.renamed",
        &channel.name,
    )
    .await;
    Ok(Json(channel_summary_full(&state, &channel).await?))
}

pub async fn delete_channel_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    delete_channel(&state.pool, server_id, channel_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.deleted",
        &channel_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_servers(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<ServerSummary>>> {
    let servers = list_servers_for_user(&state.pool, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(servers.iter().map(server_summary).collect()))
}

pub async fn join_server(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<JoinServerRequest>,
) -> ApiResult<Json<ServerSummary>> {
    let server = join_server_by_invite(&state.pool, user.user_id, &request.code)
        .await
        .map_err(map_server_error)?;
    let with_role = get_server_with_role(&state.pool, server.id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(server_summary(&with_role)))
}

pub async fn create_category_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<discord_core::servers::CreateCategoryRequest>,
) -> ApiResult<impl IntoResponse> {
    let record = crate::servers::create_category(
        &state.pool,
        server_id,
        user.user_id,
        &request.name,
        request.position,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "category.created",
        &record.name,
    )
    .await;
    Ok((StatusCode::CREATED, Json(category_summary(&record))))
}

pub async fn list_categories_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::CategorySummary>>> {
    let records = crate::servers::list_categories(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(records.iter().map(category_summary).collect()))
}

pub async fn update_category_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, category_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::UpdateCategoryRequest>,
) -> ApiResult<Json<discord_core::servers::CategorySummary>> {
    let record = crate::servers::update_category(
        &state.pool,
        server_id,
        category_id,
        user.user_id,
        request.name.as_deref(),
        request.position,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(category_summary(&record)))
}

pub async fn delete_category_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, category_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::delete_category(&state.pool, server_id, category_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "category.deleted",
        &category_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn assign_channel_category_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::AssignCategoryRequest>,
) -> ApiResult<Json<ChannelSummary>> {
    let category_id = match &request.category_id {
        None => None,
        Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| {
            error(
                StatusCode::BAD_REQUEST,
                "validation_failed",
                "category_id must be a UUID",
            )
        })?),
    };
    let record = crate::servers::assign_channel_category(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        category_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(channel_summary(&record)))
}

pub async fn add_channel_member_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::AddChannelMemberRequest>,
) -> ApiResult<StatusCode> {
    let target = Uuid::parse_str(&request.user_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "user_id must be a UUID",
        )
    })?;
    crate::servers::add_channel_member(&state.pool, server_id, channel_id, user.user_id, target)
        .await
        .map_err(map_server_error)?;
    Ok(StatusCode::CREATED)
}

pub async fn remove_channel_member_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, target_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::remove_channel_member(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        target_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_channel_members_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<MemberSummary>>> {
    let members =
        crate::servers::list_channel_members(&state.pool, server_id, channel_id, user.user_id)
            .await
            .map_err(map_server_error)?;
    Ok(Json(
        members
            .into_iter()
            .map(|member| MemberSummary {
                user_id: member.user_id.to_string(),
                username: member.username,
                display_name: member.display_name,
                role: member.role,
                status_text: member.status_text.clone(),
                avatar_file_id: member.avatar_file_id.map(|id| id.to_string()),
                timeout_until_ms: member.timeout_until_ms,
                color: member.color.filter(|c| *c > 0).map(|c| c as u32),
            })
            .collect(),
    ))
}

fn role_summary(role: &crate::servers::RoleRecord) -> discord_core::servers::RoleSummary {
    discord_core::servers::RoleSummary {
        id: role.id.to_string(),
        server_id: role.server_id.to_string(),
        name: role.name.clone(),
        permissions: role.permissions,
        position: role.position,
        is_default: role.is_default,
        color: (role.color > 0).then_some(role.color as u32),
    }
}

pub async fn create_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<discord_core::servers::CreateRoleRequest>,
) -> ApiResult<impl IntoResponse> {
    let record = crate::servers::create_role(
        &state.pool,
        server_id,
        user.user_id,
        &request.name,
        request.permissions,
        request.position,
        request.color,
    )
    .await
    .map_err(map_server_error)?;
    Ok((StatusCode::CREATED, Json(role_summary(&record))))
}

pub async fn list_roles_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::RoleSummary>>> {
    let records = crate::servers::list_roles(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(records.iter().map(role_summary).collect()))
}

pub async fn update_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, role_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::UpdateRoleRequest>,
) -> ApiResult<Json<discord_core::servers::RoleSummary>> {
    let record = crate::servers::update_role(
        &state.pool,
        server_id,
        role_id,
        user.user_id,
        request.name.as_deref(),
        request.permissions,
        request.position,
        request.color,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(role_summary(&record)))
}

pub async fn delete_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, role_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::delete_role(&state.pool, server_id, role_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn assign_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, target_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::AssignRoleRequest>,
) -> ApiResult<StatusCode> {
    let role_id = Uuid::parse_str(&request.role_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "role_id must be a UUID",
        )
    })?;
    crate::servers::assign_role_to_member(&state.pool, server_id, target_id, user.user_id, role_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "member.role_assigned",
        &role_id.to_string(),
    )
    .await;
    Ok(StatusCode::CREATED)
}

pub async fn remove_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, target_id, role_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::remove_role_from_member(
        &state.pool,
        server_id,
        target_id,
        user.user_id,
        role_id,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "member.role_removed",
        &role_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn grant_channel_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::AssignRoleRequest>,
) -> ApiResult<StatusCode> {
    let role_id = Uuid::parse_str(&request.role_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "role_id must be a UUID",
        )
    })?;
    crate::servers::grant_channel_role(&state.pool, server_id, channel_id, user.user_id, role_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.role_granted",
        &role_id.to_string(),
    )
    .await;
    Ok(StatusCode::CREATED)
}

pub async fn revoke_channel_role_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, role_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::revoke_channel_role(&state.pool, server_id, channel_id, user.user_id, role_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.role_revoked",
        &role_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

fn forum_tag_summary(
    tag: &crate::servers::ForumTagRecord,
) -> discord_core::servers::ForumTagSummary {
    discord_core::servers::ForumTagSummary {
        id: tag.id.to_string(),
        forum_id: tag.forum_id.to_string(),
        name: tag.name.clone(),
    }
}

pub async fn create_forum_tag_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, forum_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::CreateForumTagRequest>,
) -> ApiResult<impl IntoResponse> {
    let record = crate::servers::create_forum_tag(
        &state.pool,
        server_id,
        forum_id,
        user.user_id,
        &request.name,
    )
    .await
    .map_err(map_server_error)?;
    Ok((StatusCode::CREATED, Json(forum_tag_summary(&record))))
}

pub async fn list_forum_tags_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, forum_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<discord_core::servers::ForumTagSummary>>> {
    let records = crate::servers::list_forum_tags(&state.pool, server_id, forum_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(records.iter().map(forum_tag_summary).collect()))
}

pub async fn assign_forum_tag_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, forum_id, topic_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::AssignTagRequest>,
) -> ApiResult<StatusCode> {
    let tag_id = Uuid::parse_str(&request.tag_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "tag_id must be a UUID",
        )
    })?;
    crate::servers::assign_tag_to_topic(
        &state.pool,
        server_id,
        forum_id,
        topic_id,
        user.user_id,
        tag_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok(StatusCode::CREATED)
}

pub async fn list_forum_topics_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, forum_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<discord_core::servers::ForumTopicSummary>>> {
    let topics = crate::servers::list_forum_topics(&state.pool, server_id, forum_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        topics
            .into_iter()
            .map(|(topic, tags)| discord_core::servers::ForumTopicSummary {
                topic: channel_summary(&topic),
                tags,
            })
            .collect(),
    ))
}

pub async fn create_thread_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::CreateThreadRequest>,
) -> ApiResult<impl IntoResponse> {
    let root_message_id = match &request.root_message_id {
        None => None,
        Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| {
            error(
                StatusCode::BAD_REQUEST,
                "validation_failed",
                "root_message_id must be a UUID",
            )
        })?),
    };
    let record = crate::servers::create_thread(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        &request.title,
        root_message_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok((StatusCode::CREATED, Json(channel_summary(&record))))
}

pub async fn list_threads_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<ChannelSummary>>> {
    let records = crate::servers::list_threads(&state.pool, server_id, channel_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(records.iter().map(channel_summary).collect()))
}

pub async fn create_channel_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<CreateChannelRequest>,
) -> ApiResult<impl IntoResponse> {
    let kind = request.kind.as_deref().unwrap_or("text");
    let channel = crate::servers::create_channel_full(
        &state.pool,
        server_id,
        user.user_id,
        &request.name,
        request.is_private,
        kind,
        request.slowmode_seconds.unwrap_or(0),
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.created",
        &channel.name,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(channel_summary_full(&state, &channel).await?),
    ))
}

pub async fn list_audit_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::AuditEntrySummary>>> {
    let entries = crate::servers::list_audit_entries(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        entries
            .into_iter()
            .map(|entry| discord_core::servers::AuditEntrySummary {
                id: entry.id.to_string(),
                actor_id: entry.actor_id.to_string(),
                actor_username: entry.actor_username,
                actor_display_name: entry.actor_display_name,
                action: entry.action,
                target: entry.target,
                created_at_ms: entry.created_at_ms,
            })
            .collect(),
    ))
}

pub async fn list_accessible_channel_members_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<discord_core::servers::MemberSummary>>> {
    let members = crate::servers::list_accessible_channel_members(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(
        members
            .into_iter()
            .map(|member| discord_core::servers::MemberSummary {
                user_id: member.user_id.to_string(),
                username: member.username,
                display_name: member.display_name,
                role: member.role,
                status_text: member.status_text,
                avatar_file_id: member.avatar_file_id.map(|id| id.to_string()),
                timeout_until_ms: member.timeout_until_ms,
                color: member.color.filter(|c| *c > 0).map(|c| c as u32),
            })
            .collect(),
    ))
}

pub async fn set_channel_lock_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::SetChannelLockRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let locked = crate::servers::set_channel_lock(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        request.locked,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        if locked {
            "channel.locked"
        } else {
            "channel.unlocked"
        },
        &channel_id.to_string(),
    )
    .await;
    Ok(Json(serde_json::json!({
        "channel_id": channel_id.to_string(),
        "locked": locked,
    })))
}

pub async fn set_slowmode_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::SetSlowmodeRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let seconds = crate::servers::set_slowmode(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        request.seconds,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "channel.slowmode",
        &seconds.to_string(),
    )
    .await;
    Ok(Json(serde_json::json!({
        "channel_id": channel_id.to_string(),
        "slowmode_seconds": seconds,
    })))
}

pub async fn list_channels(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<ChannelSummary>>> {
    let channels = list_channels_for_member(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    let slowmodes = crate::servers::list_slowmodes_for_server(&state.pool, server_id)
        .await
        .map_err(map_server_error)?;
    let locked_channels = crate::servers::list_locked_channels(&state.pool, server_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        channels
            .iter()
            .map(|channel| {
                let seconds = slowmodes.get(&channel.id).copied().unwrap_or(0);
                let locked = locked_channels.contains(&channel.id);
                channel_summary_with_slowmode(channel, seconds, locked)
            })
            .collect(),
    ))
}

pub async fn list_members(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<MemberSummary>>> {
    let members = list_members_for_member(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        members
            .into_iter()
            .map(|member| MemberSummary {
                user_id: member.user_id.to_string(),
                username: member.username,
                display_name: member.display_name,
                role: member.role,
                status_text: member.status_text.clone(),
                avatar_file_id: member.avatar_file_id.map(|id| id.to_string()),
                timeout_until_ms: member.timeout_until_ms,
                color: member.color.filter(|c| *c > 0).map(|c| c as u32),
            })
            .collect(),
    ))
}

pub async fn ban_member_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, target_user_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::BanMemberRequest>,
) -> ApiResult<StatusCode> {
    crate::servers::ban_member(
        &state.pool,
        server_id,
        target_user_id,
        user.user_id,
        &request.reason,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "member.banned",
        &target_user_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unban_member_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, target_user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::unban_member(&state.pool, server_id, target_user_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "member.unbanned",
        &target_user_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_bans_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::BanEntrySummary>>> {
    let bans = crate::servers::list_bans(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        bans.into_iter()
            .map(|ban| discord_core::servers::BanEntrySummary {
                user_id: ban.user_id.to_string(),
                username: ban.username,
                display_name: ban.display_name,
                reason: ban.reason,
                banned_by: ban.banned_by.to_string(),
                created_at_ms: ban.created_at_ms,
            })
            .collect(),
    ))
}

pub async fn set_member_timeout_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, target_user_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::SetTimeoutRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let until_ms = crate::servers::set_member_timeout(
        &state.pool,
        server_id,
        target_user_id,
        user.user_id,
        request.timeout_seconds,
    )
    .await
    .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        if until_ms.is_some() {
            "member.timed_out"
        } else {
            "member.timeout_lifted"
        },
        &target_user_id.to_string(),
    )
    .await;
    Ok(Json(serde_json::json!({ "timeout_until_ms": until_ms })))
}

pub async fn remove_member_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, target_user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::remove_server_member(&state.pool, server_id, user.user_id, target_user_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "member.removed",
        &target_user_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_invites_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::InviteListSummary>>> {
    let invites = crate::servers::list_invites(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        invites
            .into_iter()
            .map(|invite| discord_core::servers::InviteListSummary {
                id: invite.id.to_string(),
                server_id: server_id.to_string(),
                created_by: invite.created_by.to_string(),
                created_at_ms: invite.created_at_ms,
                expires_at_ms: invite.expires_at_ms,
                max_uses: invite.max_uses,
                used_count: invite.used_count,
                revoked: invite.revoked,
            })
            .collect(),
    ))
}

pub async fn revoke_invite_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, invite_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::revoke_invite(&state.pool, server_id, invite_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "invite.revoked",
        &invite_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_invite_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<CreateInviteRequest>,
) -> ApiResult<impl IntoResponse> {
    let invite = create_invite(
        &state.pool,
        server_id,
        user.user_id,
        request.max_uses,
        request.expires_in_seconds,
    )
    .await
    .map_err(map_server_error)?;
    Ok((
        StatusCode::CREATED,
        Json(InviteSummary {
            id: invite.id.to_string(),
            server_id: invite.server_id.to_string(),
            code: invite.code,
        }),
    ))
}

fn decode_b64(value: &str, field: &'static str) -> Result<Vec<u8>, (StatusCode, Json<ErrorBody>)> {
    STANDARD.decode(value).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            format!("invalid {field}"),
        )
    })
}

pub async fn store_channel_welcome_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<StoreChannelWelcomeRequest>,
) -> ApiResult<impl IntoResponse> {
    let recipient_user_id = Uuid::parse_str(&request.recipient_user_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "invalid recipient_user_id",
        )
    })?;
    let welcome_bytes = decode_b64(&request.welcome_b64, "welcome_b64")?;
    let commit_bytes = decode_b64(&request.commit_b64, "commit_b64")?;

    let record = store_channel_welcome(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        recipient_user_id,
        &welcome_bytes,
        &commit_bytes,
    )
    .await
    .map_err(map_server_error)?;

    Ok((
        StatusCode::CREATED,
        Json(ChannelWelcomeSummary {
            id: record.id.to_string(),
            channel_id: record.channel_id.to_string(),
            sender_user_id: record.sender_user_id.to_string(),
            welcome_b64: STANDARD.encode(&record.welcome_bytes),
            commit_b64: STANDARD.encode(&record.commit_bytes),
        }),
    ))
}

pub async fn list_pending_channel_welcomes_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<ChannelWelcomeSummary>>> {
    let welcomes = list_pending_channel_welcomes(&state.pool, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        welcomes
            .into_iter()
            .map(|welcome| ChannelWelcomeSummary {
                id: welcome.id.to_string(),
                channel_id: welcome.channel_id.to_string(),
                sender_user_id: welcome.sender_user_id.to_string(),
                welcome_b64: STANDARD.encode(&welcome.welcome_bytes),
                commit_b64: STANDARD.encode(&welcome.commit_bytes),
            })
            .collect(),
    ))
}

pub async fn mark_channel_welcome_consumed_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(welcome_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let consumed = mark_channel_welcome_consumed(&state.pool, welcome_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    if !consumed {
        return Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "welcome not found",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn store_channel_commit_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<StoreChannelCommitRequest>,
) -> ApiResult<impl IntoResponse> {
    let commit_bytes = decode_b64(&request.commit_b64, "commit_b64")?;
    let record = store_channel_commit(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        &commit_bytes,
    )
    .await
    .map_err(map_server_error)?;
    Ok((
        StatusCode::CREATED,
        Json(ChannelCommitSummary {
            id: record.id.to_string(),
            channel_id: record.channel_id.to_string(),
            sender_user_id: record.sender_user_id.to_string(),
            commit_b64: STANDARD.encode(&record.commit_bytes),
        }),
    ))
}

pub async fn edit_encrypted_channel_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, message_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::EditEncryptedChannelMessageRequest>,
) -> ApiResult<Json<discord_core::servers::EncryptedChannelMessageSummary>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let ciphertext = decode_b64(&request.ciphertext_b64, "ciphertext_b64")?;
    let record = crate::servers::edit_encrypted_channel_message(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        message_id,
        &ciphertext,
    )
    .await
    .map_err(map_server_error)?;
    let summary = discord_core::servers::EncryptedChannelMessageSummary {
        id: record.id.to_string(),
        channel_id: record.channel_id.to_string(),
        sender_user_id: record.sender_user_id.to_string(),
        ciphertext_b64: STANDARD.encode(&record.ciphertext),
        created_at_ms: record.created_at_ms,
        attachment_ids: record
            .attachment_ids
            .iter()
            .map(|id| id.to_string())
            .collect(),
        reply_to_id: record.reply_to_id.map(|id| id.to_string()),
        edited_at_ms: record.edited_at_ms,
    };
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::encrypted_channel_message_updated(summary.clone()),
    )
    .await;
    Ok(Json(summary))
}

pub async fn delete_encrypted_channel_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, message_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let record = crate::servers::delete_encrypted_channel_message(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        message_id,
    )
    .await
    .map_err(map_server_error)?;
    let summary = discord_core::servers::EncryptedChannelMessageSummary {
        id: record.id.to_string(),
        channel_id: record.channel_id.to_string(),
        sender_user_id: record.sender_user_id.to_string(),
        ciphertext_b64: STANDARD.encode(&record.ciphertext),
        created_at_ms: record.created_at_ms,
        attachment_ids: record
            .attachment_ids
            .iter()
            .map(|id| id.to_string())
            .collect(),
        reply_to_id: record.reply_to_id.map(|id| id.to_string()),
        edited_at_ms: record.edited_at_ms,
    };
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::encrypted_channel_message_deleted(summary),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) fn pinned_summary(
    record: &crate::servers::PinnedMessageRecord,
) -> discord_core::servers::PinnedMessageSummary {
    discord_core::servers::PinnedMessageSummary {
        message_id: record.message_id.to_string(),
        kind: record.kind.clone(),
        pinned_by: record.pinned_by.to_string(),
        pinned_by_display_name: record.pinned_by_display_name.clone(),
        pinned_at_ms: record.pinned_at_ms,
        author_id: record.author_id.to_string(),
        author_display_name: record.author_display_name.clone(),
        body: record.body.clone(),
        ciphertext_b64: record
            .ciphertext
            .as_deref()
            .map(|bytes| STANDARD.encode(bytes)),
        message_created_at_ms: record.message_created_at_ms,
    }
}

pub async fn pin_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::PinMessageRequest>,
) -> ApiResult<impl IntoResponse> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let message_id = Uuid::parse_str(&request.message_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "message_id must be a uuid",
        )
    })?;
    let record = crate::servers::pin_message(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        message_id,
        &request.kind,
    )
    .await
    .map_err(map_server_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::channel_pinned(&channel_id.to_string()),
    )
    .await;
    Ok((StatusCode::CREATED, Json(pinned_summary(&record))))
}

pub async fn unpin_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, message_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::unpin_message(&state.pool, server_id, channel_id, user.user_id, message_id)
        .await
        .map_err(map_server_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::channel_unpinned(&channel_id.to_string()),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_pinned_messages_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<discord_core::servers::PinnedMessageSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let records = crate::servers::list_pinned_messages(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(records.iter().map(pinned_summary).collect()))
}

pub async fn send_encrypted_channel_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::servers::SendEncryptedChannelMessageRequest>,
) -> ApiResult<impl IntoResponse> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let ciphertext = decode_b64(&request.ciphertext_b64, "ciphertext_b64")?;
    let attachment_ids = crate::files::parse_attachment_ids(&request.attachment_ids)
        .map_err(|message| error(StatusCode::BAD_REQUEST, "validation_failed", message))?;
    let reply_to_id = crate::files::parse_optional_uuid(&request.reply_to_id, "reply_to_id")
        .map_err(|message| error(StatusCode::BAD_REQUEST, "validation_failed", message))?;
    let record = crate::servers::send_encrypted_channel_message(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        &ciphertext,
        &attachment_ids,
        reply_to_id,
    )
    .await
    .map_err(map_server_error)?;
    let summary = discord_core::servers::EncryptedChannelMessageSummary {
        id: record.id.to_string(),
        channel_id: record.channel_id.to_string(),
        sender_user_id: record.sender_user_id.to_string(),
        ciphertext_b64: STANDARD.encode(&record.ciphertext),
        created_at_ms: record.created_at_ms,
        attachment_ids: record
            .attachment_ids
            .iter()
            .map(|id| id.to_string())
            .collect(),
        reply_to_id: record.reply_to_id.map(|id| id.to_string()),
        edited_at_ms: record.edited_at_ms,
    };
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::encrypted_channel_message_created(summary.clone()),
    )
    .await;
    Ok((StatusCode::CREATED, Json(summary)))
}

#[derive(Debug, serde::Deserialize)]
pub struct EncryptedHistoryQuery {
    pub limit: Option<u32>,
    pub before: Option<i64>,
}

pub async fn list_encrypted_channel_messages_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    axum::extract::Query(query): axum::extract::Query<EncryptedHistoryQuery>,
) -> ApiResult<Json<Vec<discord_core::servers::EncryptedChannelMessageSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let messages = crate::servers::list_encrypted_channel_messages(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        query.limit.unwrap_or(50),
        query.before,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(
        messages
            .iter()
            .map(
                |record| discord_core::servers::EncryptedChannelMessageSummary {
                    id: record.id.to_string(),
                    channel_id: record.channel_id.to_string(),
                    sender_user_id: record.sender_user_id.to_string(),
                    ciphertext_b64: STANDARD.encode(&record.ciphertext),
                    created_at_ms: record.created_at_ms,
                    attachment_ids: record
                        .attachment_ids
                        .iter()
                        .map(|id| id.to_string())
                        .collect(),
                    reply_to_id: record.reply_to_id.map(|id| id.to_string()),
                    edited_at_ms: record.edited_at_ms,
                },
            )
            .collect(),
    ))
}

pub async fn list_channel_commits_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<ChannelCommitSummary>>> {
    let commits = list_channel_commits(&state.pool, server_id, channel_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(
        commits
            .into_iter()
            .map(|commit| ChannelCommitSummary {
                id: commit.id.to_string(),
                channel_id: commit.channel_id.to_string(),
                sender_user_id: commit.sender_user_id.to_string(),
                commit_b64: STANDARD.encode(&commit.commit_bytes),
            })
            .collect(),
    ))
}
