use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::messages::{
    delete_message_in_server, edit_message_in_server, list_messages_in_server,
    send_message_in_server, MessageError, MessageRecord,
};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use discord_core::messages::{
    CreateMessageRequest, CreatePollRequest, MessageSummary, PollOptionSummary, PollSummary,
    VotePollRequest,
};
use serde::Deserialize;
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

pub(crate) fn map_message_error(message_error: MessageError) -> (StatusCode, Json<ErrorBody>) {
    match message_error {
        MessageError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        MessageError::ChannelNotFound => {
            error(StatusCode::NOT_FOUND, "not_found", "channel not found")
        }
        MessageError::MessageNotFound => {
            error(StatusCode::NOT_FOUND, "not_found", "message not found")
        }
        MessageError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        MessageError::Database(db_error) => {
            tracing::error!(error = %db_error, "message request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        MessageError::Store(store_error) => {
            tracing::error!(error = %store_error, "message store request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

pub(crate) fn summary(message: &MessageRecord) -> MessageSummary {
    MessageSummary {
        id: message.id.to_string(),
        channel_id: message.channel_id.to_string(),
        author_id: message.author_id.to_string(),
        body: message.body.clone(),
        created_at_ms: message.created_at_ms,
        edited_at_ms: message.edited_at_ms,
        attachment_ids: message
            .attachment_ids
            .iter()
            .map(|id| id.to_string())
            .collect(),
        reply_to_id: message.reply_to_id.map(|id| id.to_string()),
        webhook_name: message.webhook_name.clone(),
    }
}

fn require_scylla(state: &AppState) -> ApiResult<&scylla::client::session::Session> {
    state.scylla.as_deref().ok_or_else(|| {
        error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        )
    })
}

pub async fn edit_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, message_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(request): Json<CreateMessageRequest>,
) -> ApiResult<Json<MessageSummary>> {
    let scylla = require_scylla(&state)?;
    let message = edit_message_in_server(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        message_id,
        user.user_id,
        &request.body,
    )
    .await
    .map_err(map_message_error)?;
    let summary = summary(&message);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::message_updated(summary.clone()),
    )
    .await;
    Ok(Json(summary))
}

pub async fn delete_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, message_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let scylla = require_scylla(&state)?;
    let message = delete_message_in_server(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        message_id,
        user.user_id,
    )
    .await
    .map_err(map_message_error)?;
    if message.author_id != user.user_id {
        crate::servers::log_audit(
            &state.pool,
            server_id,
            user.user_id,
            "message.moderated",
            &message_id.to_string(),
        )
        .await;
    }
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::message_deleted(summary(&message)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<u32>,
    pub before: Option<i64>,
}

fn poll_summary(record: &crate::messages::PollRecord) -> PollSummary {
    PollSummary {
        id: record.id.to_string(),
        channel_id: record.channel_id.to_string(),
        message_id: record.message_id.to_string(),
        question: record.question.clone(),
        created_by: record.created_by.to_string(),
        options: record
            .options
            .iter()
            .map(|option| PollOptionSummary {
                id: option.id.to_string(),
                label: option.label.clone(),
                votes: option.votes,
            })
            .collect(),
        total_votes: record.total_votes,
        expires_at_ms: record.expires_at_ms,
        user_vote_option_id: record.user_vote_option_id.map(|id| id.to_string()),
    }
}

pub async fn create_poll_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<CreatePollRequest>,
) -> ApiResult<impl IntoResponse> {
    let scylla = require_scylla(&state)?;
    let record = crate::messages::create_poll(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        &request.question,
        &request.options,
        request.duration_seconds,
    )
    .await
    .map_err(map_message_error)?;
    let summary = poll_summary(&record);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::poll_created(summary.clone()),
    )
    .await;
    Ok((StatusCode::CREATED, Json(summary)))
}

pub async fn get_poll_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((_, _, poll_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<Json<PollSummary>> {
    let record = crate::messages::get_poll(&state.pool, poll_id, user.user_id)
        .await
        .map_err(map_message_error)?;
    Ok(Json(poll_summary(&record)))
}

pub async fn list_polls_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<PollSummary>>> {
    let records =
        crate::messages::list_polls_for_channel(&state.pool, server_id, channel_id, user.user_id)
            .await
            .map_err(map_message_error)?;
    Ok(Json(records.iter().map(poll_summary).collect()))
}

pub async fn vote_poll_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((_, _, poll_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(request): Json<VotePollRequest>,
) -> ApiResult<Json<PollSummary>> {
    let option_id = Uuid::parse_str(&request.option_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "option_id must be a uuid",
        )
    })?;
    let record = crate::messages::vote_poll(&state.pool, poll_id, user.user_id, option_id)
        .await
        .map_err(map_message_error)?;
    let summary = poll_summary(&record);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::poll_voted(summary.clone()),
    )
    .await;
    Ok(Json(summary))
}

pub async fn delete_poll_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((_, channel_id, poll_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::messages::delete_poll(&state.pool, poll_id, user.user_id)
        .await
        .map_err(map_message_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::poll_deleted(&channel_id.to_string()),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn send_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<CreateMessageRequest>,
) -> ApiResult<impl IntoResponse> {
    let scylla = require_scylla(&state)?;
    let mut attachment_ids = Vec::with_capacity(request.attachment_ids.len());
    for raw_id in &request.attachment_ids {
        match Uuid::parse_str(raw_id) {
            Ok(parsed) => attachment_ids.push(parsed),
            Err(_) => {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "validation_failed",
                    "attachment_ids must be UUIDs",
                ));
            }
        }
    }
    let reply_to_id = crate::files::parse_optional_uuid(&request.reply_to_id, "reply_to_id")
        .map_err(|message| error(StatusCode::BAD_REQUEST, "validation_failed", message))?;
    let message = send_message_in_server(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        &request.body,
        &attachment_ids,
        reply_to_id,
    )
    .await
    .map_err(map_message_error)?;
    let summary = summary(&message);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::message_created(summary.clone()),
    )
    .await;
    Ok((StatusCode::CREATED, Json(summary)))
}

pub async fn list_messages(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<HistoryQuery>,
) -> ApiResult<Json<Vec<MessageSummary>>> {
    let scylla = require_scylla(&state)?;
    let limit = crate::messages::normalize_limit(query.limit).map_err(map_message_error)?;
    let messages = list_messages_in_server(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        user.user_id,
        limit,
        query.before,
    )
    .await
    .map_err(map_message_error)?;
    Ok(Json(messages.iter().map(summary).collect()))
}
