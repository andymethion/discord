use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::servers::{
    create_channel, create_invite, create_server, get_server_with_role, join_server_by_invite,
    list_channels_for_member, list_members_for_member, list_servers_for_user, ChannelRecord,
    EncryptionMode, ServerError, ServerRecord, ServerWithRole,
};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use discord_core::servers::{
    ChannelSummary, CreateChannelRequest, CreateInviteRequest, CreateServerRequest, InviteSummary,
    JoinServerRequest, MemberSummary, ServerSummary,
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

fn map_server_error(server_error: ServerError) -> (StatusCode, Json<ErrorBody>) {
    match server_error {
        ServerError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        ServerError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        ServerError::ServerNotFound | ServerError::ChannelNotFound => {
            error(StatusCode::NOT_FOUND, "not_found", "not found")
        }
        ServerError::InvalidInvite => error(
            StatusCode::BAD_REQUEST,
            "invalid_invite",
            "invalid or expired invitation",
        ),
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
    }
}

fn created_summary(record: &ServerRecord, role: &str) -> ServerSummary {
    ServerSummary {
        id: record.id.to_string(),
        name: record.name.clone(),
        encryption_mode: record.encryption_mode.clone(),
        owner_id: record.owner_id.to_string(),
        role: role.to_string(),
    }
}

fn channel_summary(channel: &ChannelRecord) -> ChannelSummary {
    ChannelSummary {
        id: channel.id.to_string(),
        server_id: channel.server_id.to_string(),
        name: channel.name.clone(),
        kind: channel.kind.clone(),
        position: channel.position,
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

pub async fn create_channel_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(request): Json<CreateChannelRequest>,
) -> ApiResult<impl IntoResponse> {
    let channel = create_channel(&state.pool, server_id, user.user_id, &request.name)
        .await
        .map_err(map_server_error)?;
    Ok((StatusCode::CREATED, Json(channel_summary(&channel))))
}

pub async fn list_channels(
    State(state): State<AppState>,
    user: AuthUser,
    Path(server_id): Path<Uuid>,
) -> ApiResult<Json<Vec<ChannelSummary>>> {
    let channels = list_channels_for_member(&state.pool, server_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    Ok(Json(channels.iter().map(channel_summary).collect()))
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
            })
            .collect(),
    ))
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
