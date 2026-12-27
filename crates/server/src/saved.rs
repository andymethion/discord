use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use discord_core::messages::{SaveMessageRequest, SavedMessageSummary};
use sqlx::PgPool;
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

#[derive(Debug)]
pub enum SavedError {
    Validation {
        field: &'static str,
        message: String,
    },
    Forbidden,
    Database(sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct SavedMessageRecord {
    pub kind: String,
    pub context_id: Uuid,
    pub message_id: Uuid,
    pub created_at_ms: i64,
}

fn validate_kind(kind: &str) -> Result<(), SavedError> {
    match kind {
        "channel" | "direct" | "group" => Ok(()),
        _ => Err(SavedError::Validation {
            field: "kind",
            message: "must be channel, direct, or group".to_string(),
        }),
    }
}

async fn check_access(
    pool: &PgPool,
    kind: &str,
    context_id: Uuid,
    actor_id: Uuid,
) -> Result<(), SavedError> {
    let allowed = match kind {
        "channel" => crate::messages::user_can_read_channel(pool, context_id, actor_id)
            .await
            .map_err(|error| match error {
                crate::messages::MessageError::Database(db_error) => SavedError::Database(db_error),
                other => SavedError::Validation {
                    field: "context_id",
                    message: other.to_string(),
                },
            })?,
        "direct" => crate::conversations::user_is_direct_participant(pool, context_id, actor_id)
            .await
            .map_err(|error| SavedError::Validation {
                field: "context_id",
                message: error.to_string(),
            })?,
        "group" => crate::groups::user_is_group_participant(pool, context_id, actor_id)
            .await
            .map_err(|error| SavedError::Validation {
                field: "context_id",
                message: error.to_string(),
            })?,
        _ => {
            return Err(SavedError::Validation {
                field: "kind",
                message: "must be channel, direct, or group".to_string(),
            })
        }
    };
    if allowed {
        Ok(())
    } else {
        Err(SavedError::Forbidden)
    }
}

pub async fn save_message(
    pool: &PgPool,
    actor_id: Uuid,
    kind: &str,
    context_id: Uuid,
    message_id: Uuid,
) -> Result<SavedMessageRecord, SavedError> {
    validate_kind(kind)?;
    check_access(pool, kind, context_id, actor_id).await?;
    sqlx::query(
        "INSERT INTO saved_messages (user_id, kind, context_id, message_id) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(actor_id)
    .bind(kind)
    .bind(context_id)
    .bind(message_id)
    .execute(pool)
    .await
    .map_err(SavedError::Database)?;
    let record: Option<SavedMessageRecord> = sqlx::query_as(
        "SELECT kind, context_id, message_id, (extract(epoch from created_at) * 1000)::bigint AS created_at_ms FROM saved_messages WHERE user_id = $1 AND kind = $2 AND context_id = $3 AND message_id = $4",
    )
    .bind(actor_id)
    .bind(kind)
    .bind(context_id)
    .bind(message_id)
    .fetch_optional(pool)
    .await
    .map_err(SavedError::Database)?;
    record.ok_or(SavedError::Forbidden)
}

pub async fn list_saved_messages(
    pool: &PgPool,
    actor_id: Uuid,
) -> Result<Vec<SavedMessageRecord>, SavedError> {
    let rows = sqlx::query_as(
        "SELECT kind, context_id, message_id, (extract(epoch from created_at) * 1000)::bigint AS created_at_ms FROM saved_messages WHERE user_id = $1 ORDER BY created_at DESC, kind, context_id, message_id",
    )
    .bind(actor_id)
    .fetch_all(pool)
    .await
    .map_err(SavedError::Database)?;
    Ok(rows)
}

pub async fn remove_saved_message(
    pool: &PgPool,
    actor_id: Uuid,
    kind: &str,
    context_id: Uuid,
    message_id: Uuid,
) -> Result<(), SavedError> {
    validate_kind(kind)?;
    sqlx::query(
        "DELETE FROM saved_messages WHERE user_id = $1 AND kind = $2 AND context_id = $3 AND message_id = $4",
    )
    .bind(actor_id)
    .bind(kind)
    .bind(context_id)
    .bind(message_id)
    .execute(pool)
    .await
    .map_err(SavedError::Database)?;
    Ok(())
}

fn map_saved_error(saved_error: SavedError) -> (StatusCode, Json<ErrorBody>) {
    match saved_error {
        SavedError::Validation { field, message } => error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            format!("invalid {field}: {message}"),
        ),
        SavedError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        SavedError::Database(db_error) => {
            tracing::error!(error = %db_error, "saved messages failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

fn parse_uuid(value: &str, field: &'static str) -> Result<Uuid, SavedError> {
    Uuid::parse_str(value).map_err(|_| SavedError::Validation {
        field,
        message: "must be a UUID".to_string(),
    })
}

fn summary(record: &SavedMessageRecord) -> SavedMessageSummary {
    SavedMessageSummary {
        kind: record.kind.clone(),
        context_id: record.context_id.to_string(),
        message_id: record.message_id.to_string(),
        created_at_ms: record.created_at_ms,
    }
}

pub async fn save_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<SaveMessageRequest>,
) -> ApiResult<(StatusCode, Json<SavedMessageSummary>)> {
    let context_id = parse_uuid(&request.context_id, "context_id").map_err(map_saved_error)?;
    let message_id = parse_uuid(&request.message_id, "message_id").map_err(map_saved_error)?;
    let record = save_message(
        &state.pool,
        user.user_id,
        &request.kind,
        context_id,
        message_id,
    )
    .await
    .map_err(map_saved_error)?;
    Ok((StatusCode::CREATED, Json(summary(&record))))
}

pub async fn list_saved_messages_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<SavedMessageSummary>>> {
    let rows = list_saved_messages(&state.pool, user.user_id)
        .await
        .map_err(map_saved_error)?;
    Ok(Json(rows.iter().map(summary).collect()))
}

pub async fn remove_saved_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((kind, context_id, message_id)): Path<(String, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    remove_saved_message(&state.pool, user.user_id, &kind, context_id, message_id)
        .await
        .map_err(map_saved_error)?;
    Ok(StatusCode::NO_CONTENT)
}
