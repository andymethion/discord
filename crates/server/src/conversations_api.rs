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
    CreateDirectConversationRequest, DirectConversationResponse, PendingWelcomeSummary,
    StoreWelcomeRequest, StoreWelcomeResponse,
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
