use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::servers::ServerError;
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use discord_core::voice::{JoinVoiceResponse, VoiceParticipantSummary};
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
            tracing::error!(error = %store_error, "voice request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        ServerError::Database(db_error) => {
            tracing::error!(error = %db_error, "voice request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

pub async fn join_dm_voice_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
) -> ApiResult<Json<JoinVoiceResponse>> {
    let (room_name, token) = crate::voice::mint_dm_voice_token(
        &state.pool,
        &state.config,
        conversation_id,
        user.user_id,
    )
    .await
    .map_err(map_server_error)?;
    Ok(Json(JoinVoiceResponse {
        livekit_url: state.config.livekit_ws_url.clone(),
        token,
        room_name,
    }))
}

pub async fn join_group_voice_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
) -> ApiResult<Json<JoinVoiceResponse>> {
    let (room_name, token) =
        crate::voice::mint_group_voice_token(&state.pool, &state.config, group_id, user.user_id)
            .await
            .map_err(map_server_error)?;
    Ok(Json(JoinVoiceResponse {
        livekit_url: state.config.livekit_ws_url.clone(),
        token,
        room_name,
    }))
}

pub async fn join_voice_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<JoinVoiceResponse>> {
    let (room_name, token) = crate::voice::join_voice_channel(
        &state.pool,
        &state.config,
        server_id,
        channel_id,
        user.user_id,
    )
    .await
    .map_err(map_server_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::voice_joined(
            &channel_id.to_string(),
            &user.user_id.to_string(),
        ),
    )
    .await;
    Ok(Json(JoinVoiceResponse {
        livekit_url: state.config.livekit_ws_url.clone(),
        token,
        room_name,
    }))
}

pub async fn leave_voice_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<serde_json::Value>> {
    crate::voice::leave_voice_channel(&state.pool, server_id, channel_id, user.user_id)
        .await
        .map_err(map_server_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::voice_left(
            &channel_id.to_string(),
            &user.user_id.to_string(),
        ),
    )
    .await;
    Ok(Json(serde_json::json!({"left": true})))
}

pub async fn list_voice_participants_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<VoiceParticipantSummary>>> {
    let participants =
        crate::voice::list_voice_participants(&state.pool, server_id, channel_id, user.user_id)
            .await
            .map_err(map_server_error)?;
    Ok(Json(
        participants
            .into_iter()
            .map(|participant| VoiceParticipantSummary {
                user_id: participant.user_id.to_string(),
                username: participant.username,
                display_name: participant.display_name,
            })
            .collect(),
    ))
}
