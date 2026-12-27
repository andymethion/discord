use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::conversations::{
    create_or_get_direct_conversation, list_pending_welcomes, mark_welcome_consumed, store_welcome,
    ConversationError,
};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use discord_core::conversations::{
    CreateDirectConversationRequest, DirectConversationResponse, DirectMessageSummary,
    EditDirectMessageRequest, PendingWelcomeSummary, SendDirectMessageRequest, StoreWelcomeRequest,
    StoreWelcomeResponse,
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

fn map_conversation_error(conversation_error: ConversationError) -> (StatusCode, Json<ErrorBody>) {
    match conversation_error {
        ConversationError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        ConversationError::NotFound => error(StatusCode::NOT_FOUND, "not_found", "not found"),
        ConversationError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        ConversationError::Store(store_error) => {
            tracing::error!(error = %store_error, "direct message store request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        ConversationError::Database(db_error) => {
            tracing::error!(error = %db_error, "conversation request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

fn parse_uuid(value: &str, field: &'static str) -> Result<Uuid, (StatusCode, Json<ErrorBody>)> {
    Uuid::parse_str(value).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            format!("invalid {field}"),
        )
    })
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

pub async fn create_direct_conversation(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<CreateDirectConversationRequest>,
) -> ApiResult<impl IntoResponse> {
    let peer_user_id = parse_uuid(&request.peer_user_id, "peer_user_id")?;
    let peer_device_id = parse_uuid(&request.peer_device_id, "peer_device_id")?;

    let conversation = create_or_get_direct_conversation(&state.pool, user.user_id, peer_user_id)
        .await
        .map_err(map_conversation_error)?;

    let key_package = crate::auth::devices::fetch_next_key_package(&state.pool, peer_device_id)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "fetch key package failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    Ok((
        StatusCode::CREATED,
        Json(DirectConversationResponse {
            conversation_id: conversation.id.to_string(),
            peer_user_id: peer_user_id.to_string(),
            key_package_b64: key_package.map(|record| STANDARD.encode(&record.key_package)),
        }),
    ))
}

pub async fn store_welcome_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
    Json(request): Json<StoreWelcomeRequest>,
) -> ApiResult<impl IntoResponse> {
    let recipient_user_id = parse_uuid(&request.recipient_user_id, "recipient_user_id")?;
    let welcome_bytes = decode_b64(&request.welcome_b64, "welcome_b64")?;
    let commit_bytes = decode_b64(&request.commit_b64, "commit_b64")?;

    let id = store_welcome(
        &state.pool,
        conversation_id,
        user.user_id,
        recipient_user_id,
        &welcome_bytes,
        &commit_bytes,
    )
    .await
    .map_err(map_conversation_error)?;

    Ok((
        StatusCode::CREATED,
        Json(StoreWelcomeResponse {
            id: id.to_string(),
            conversation_id: conversation_id.to_string(),
        }),
    ))
}

pub async fn list_pending_welcomes_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<PendingWelcomeSummary>>> {
    let welcomes = list_pending_welcomes(&state.pool, user.user_id)
        .await
        .map_err(map_conversation_error)?;
    Ok(Json(
        welcomes
            .into_iter()
            .map(|welcome| PendingWelcomeSummary {
                id: welcome.id.to_string(),
                conversation_id: welcome.conversation_id.to_string(),
                sender_user_id: welcome.sender_user_id.to_string(),
                welcome_b64: STANDARD.encode(&welcome.welcome_bytes),
                commit_b64: STANDARD.encode(&welcome.commit_bytes),
            })
            .collect(),
    ))
}

fn direct_summary(record: &crate::conversations::DirectMessageRecord) -> DirectMessageSummary {
    DirectMessageSummary {
        id: record.id.to_string(),
        conversation_id: record.conversation_id.to_string(),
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
    }
}

pub async fn send_direct_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
    Json(request): Json<SendDirectMessageRequest>,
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
    let record = crate::conversations::send_direct_message(
        &state.pool,
        scylla,
        conversation_id,
        user.user_id,
        &ciphertext,
        &attachment_ids,
        reply_to_id,
    )
    .await
    .map_err(map_conversation_error)?;
    let summary = direct_summary(&record);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::direct_message_created(summary.clone()),
    )
    .await;
    Ok((StatusCode::CREATED, Json(summary)))
}

pub async fn edit_direct_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((conversation_id, message_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<EditDirectMessageRequest>,
) -> ApiResult<Json<DirectMessageSummary>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let ciphertext = decode_b64(&request.ciphertext_b64, "ciphertext_b64")?;
    let record = crate::conversations::edit_direct_message(
        &state.pool,
        scylla,
        conversation_id,
        user.user_id,
        message_id,
        &ciphertext,
    )
    .await
    .map_err(map_conversation_error)?;
    let summary = direct_summary(&record);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::direct_message_updated(summary.clone()),
    )
    .await;
    Ok(Json(summary))
}

pub async fn delete_direct_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((conversation_id, message_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let record = crate::conversations::delete_direct_message(
        &state.pool,
        scylla,
        conversation_id,
        user.user_id,
        message_id,
    )
    .await
    .map_err(map_conversation_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::direct_message_deleted(direct_summary(&record)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, serde::Deserialize)]
pub struct DirectHistoryQuery {
    pub limit: Option<u32>,
    pub before: Option<i64>,
}

pub async fn list_direct_messages_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
    axum::extract::Query(query): axum::extract::Query<DirectHistoryQuery>,
) -> ApiResult<Json<Vec<DirectMessageSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let messages = crate::conversations::list_direct_messages(
        &state.pool,
        scylla,
        conversation_id,
        user.user_id,
        query.limit.unwrap_or(50),
        query.before,
    )
    .await
    .map_err(map_conversation_error)?;
    Ok(Json(messages.iter().map(direct_summary).collect()))
}

pub async fn close_direct_conversation_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    crate::conversations::hide_direct_conversation(&state.pool, conversation_id, user.user_id)
        .await
        .map_err(map_conversation_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn pin_direct_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
    Json(request): Json<serde_json::Value>,
) -> ApiResult<(
    StatusCode,
    Json<discord_core::servers::PinnedMessageSummary>,
)> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let message_id = parse_pin_message_id(&request)?;
    let record = crate::servers::pin_direct_message(
        &state.pool,
        scylla,
        conversation_id,
        message_id,
        user.user_id,
    )
    .await
    .map_err(crate::servers_api::map_server_error)?;
    Ok((
        StatusCode::CREATED,
        Json(crate::servers_api::pinned_summary(&record)),
    ))
}

pub async fn unpin_direct_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((conversation_id, message_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::unpin_direct_message(&state.pool, conversation_id, message_id, user.user_id)
        .await
        .map_err(crate::servers_api::map_server_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_direct_pins_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::PinnedMessageSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let records =
        crate::servers::list_direct_pins(&state.pool, scylla, conversation_id, user.user_id)
            .await
            .map_err(crate::servers_api::map_server_error)?;
    Ok(Json(
        records
            .iter()
            .map(crate::servers_api::pinned_summary)
            .collect(),
    ))
}

fn parse_pin_message_id(request: &serde_json::Value) -> ApiResult<Uuid> {
    let raw = request
        .get("message_id")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    Uuid::parse_str(raw).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "message_id must be a uuid",
        )
    })
}

pub async fn list_direct_conversations_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<discord_core::conversations::DirectConversationListItem>>> {
    let conversations = crate::conversations::list_direct_conversations(&state.pool, user.user_id)
        .await
        .map_err(map_conversation_error)?;
    Ok(Json(
        conversations
            .into_iter()
            .map(
                |conversation| discord_core::conversations::DirectConversationListItem {
                    conversation_id: conversation.conversation_id.to_string(),
                    peer_user_id: conversation.peer_user_id.to_string(),
                    peer_username: conversation.peer_username,
                    peer_display_name: conversation.peer_display_name,
                },
            )
            .collect(),
    ))
}

pub async fn store_commit_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
    Json(request): Json<discord_core::conversations::StoreCommitRequest>,
) -> ApiResult<impl IntoResponse> {
    let commit_bytes = decode_b64(&request.commit_b64, "commit_b64")?;
    let record = crate::conversations::store_commit(
        &state.pool,
        conversation_id,
        user.user_id,
        &commit_bytes,
    )
    .await
    .map_err(map_conversation_error)?;

    Ok((
        StatusCode::CREATED,
        Json(discord_core::conversations::CommitSummary {
            id: record.id.to_string(),
            conversation_id: record.conversation_id.to_string(),
            sender_user_id: record.sender_user_id.to_string(),
            commit_b64: STANDARD.encode(&record.commit_bytes),
        }),
    ))
}

pub async fn list_commits_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::conversations::CommitSummary>>> {
    let commits = crate::conversations::list_commits(&state.pool, conversation_id, user.user_id)
        .await
        .map_err(map_conversation_error)?;
    Ok(Json(
        commits
            .into_iter()
            .map(|commit| discord_core::conversations::CommitSummary {
                id: commit.id.to_string(),
                conversation_id: commit.conversation_id.to_string(),
                sender_user_id: commit.sender_user_id.to_string(),
                commit_b64: STANDARD.encode(&commit.commit_bytes),
            })
            .collect(),
    ))
}

pub async fn mark_welcome_consumed_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(welcome_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let consumed = mark_welcome_consumed(&state.pool, welcome_id, user.user_id)
        .await
        .map_err(map_conversation_error)?;
    if !consumed {
        return Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "welcome not found",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}
