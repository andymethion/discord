use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::servers::ServerError;
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use discord_core::messages::{CreatedWebhookSummary, WebhookSummary};
use sha2::{Digest, Sha256};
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

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct WebhookRecord {
    pub id: Uuid,
    pub channel_id: Uuid,
    pub name: String,
    pub created_at_ms: i64,
}

fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn validate_webhook_name(name: &str) -> Result<String, ServerError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 80 {
        return Err(ServerError::Validation {
            field: "name",
            message: "must be 1-80 characters".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

async fn require_text_channel(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
) -> Result<(), ServerError> {
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT c.server_id, c.kind, s.encryption_mode FROM channels c JOIN servers s ON s.id = c.server_id WHERE c.id = $1",
    )
    .bind(channel_id)
    .fetch_optional(pool)
    .await?;
    let Some((channel_server_id, kind, encryption_mode)) = row else {
        return Err(ServerError::ChannelNotFound);
    };
    if channel_server_id != server_id {
        return Err(ServerError::ChannelNotFound);
    }
    if encryption_mode == "encrypted" {
        return Err(ServerError::Validation {
            field: "encryption_mode",
            message: "webhooks are not supported on encrypted servers".to_string(),
        });
    }
    if kind != "text" {
        return Err(ServerError::Validation {
            field: "kind",
            message: "webhooks require a text channel".to_string(),
        });
    }
    Ok(())
}

pub async fn create_webhook(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
    name: &str,
) -> Result<(WebhookRecord, String), ServerError> {
    crate::servers::require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_WEBHOOKS,
    )
    .await?;
    require_text_channel(pool, server_id, channel_id).await?;
    let name = validate_webhook_name(name)?;
    let token: String = rand::random::<[u8; 32]>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let record: WebhookRecord = sqlx::query_as(
        "INSERT INTO webhooks (server_id, channel_id, name, token_hash, created_by) VALUES ($1, $2, $3, $4, $5) RETURNING id, channel_id, name, (extract(epoch from created_at) * 1000)::bigint AS created_at_ms",
    )
    .bind(server_id)
    .bind(channel_id)
    .bind(&name)
    .bind(hash_token(&token))
    .bind(actor_id)
    .fetch_one(pool)
    .await?;
    Ok((record, token))
}

pub async fn list_webhooks(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> Result<Vec<WebhookRecord>, ServerError> {
    crate::servers::require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_WEBHOOKS,
    )
    .await?;
    require_text_channel(pool, server_id, channel_id).await?;
    let rows = sqlx::query_as(
        "SELECT id, channel_id, name, (extract(epoch from created_at) * 1000)::bigint AS created_at_ms FROM webhooks WHERE server_id = $1 AND channel_id = $2 ORDER BY created_at, id",
    )
    .bind(server_id)
    .bind(channel_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn delete_webhook(
    pool: &PgPool,
    server_id: Uuid,
    channel_id: Uuid,
    webhook_id: Uuid,
    actor_id: Uuid,
) -> Result<(), ServerError> {
    crate::servers::require_permission(
        pool,
        server_id,
        actor_id,
        discord_core::servers::PERM_MANAGE_WEBHOOKS,
    )
    .await?;
    let result =
        sqlx::query("DELETE FROM webhooks WHERE id = $1 AND server_id = $2 AND channel_id = $3")
            .bind(webhook_id)
            .bind(server_id)
            .bind(channel_id)
            .execute(pool)
            .await?;
    if result.rows_affected() == 0 {
        return Err(ServerError::ChannelNotFound);
    }
    Ok(())
}

fn summary(record: &WebhookRecord) -> WebhookSummary {
    WebhookSummary {
        id: record.id.to_string(),
        channel_id: record.channel_id.to_string(),
        name: record.name.clone(),
        created_at_ms: record.created_at_ms,
    }
}

pub async fn create_webhook_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<discord_core::messages::CreateWebhookRequest>,
) -> ApiResult<(StatusCode, Json<CreatedWebhookSummary>)> {
    let (record, token) = create_webhook(
        &state.pool,
        server_id,
        channel_id,
        user.user_id,
        &request.name,
    )
    .await
    .map_err(crate::servers_api::map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "webhook.created",
        &record.name,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(CreatedWebhookSummary {
            id: record.id.to_string(),
            channel_id: record.channel_id.to_string(),
            name: record.name.clone(),
            created_at_ms: record.created_at_ms,
            token,
        }),
    ))
}

pub async fn list_webhooks_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<WebhookSummary>>> {
    let records = list_webhooks(&state.pool, server_id, channel_id, user.user_id)
        .await
        .map_err(crate::servers_api::map_server_error)?;
    Ok(Json(records.iter().map(summary).collect()))
}

pub async fn delete_webhook_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, webhook_id)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    delete_webhook(&state.pool, server_id, channel_id, webhook_id, user.user_id)
        .await
        .map_err(crate::servers_api::map_server_error)?;
    crate::servers::log_audit(
        &state.pool,
        server_id,
        user.user_id,
        "webhook.deleted",
        &webhook_id.to_string(),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub struct ExecuteWebhookRequest {
    pub content: String,
    pub token: String,
}

pub async fn execute_webhook_handler(
    State(state): State<AppState>,
    Path(webhook_id): Path<Uuid>,
    Json(request): Json<ExecuteWebhookRequest>,
) -> ApiResult<StatusCode> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let row: Option<(Uuid, Uuid, String, String, Uuid)> = sqlx::query_as(
        "SELECT server_id, channel_id, name, token_hash, created_by FROM webhooks WHERE id = $1",
    )
    .bind(webhook_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "webhook lookup failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;
    let Some((server_id, channel_id, name, token_hash, created_by)) = row else {
        return Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "webhook not found",
        ));
    };
    if hash_token(&request.token) != token_hash {
        return Err(error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "invalid webhook token",
        ));
    }
    require_text_channel(&state.pool, server_id, channel_id)
        .await
        .map_err(crate::servers_api::map_server_error)?;
    let record = crate::messages::send_webhook_message(
        &state.pool,
        scylla,
        server_id,
        channel_id,
        created_by,
        &name,
        &request.content,
    )
    .await
    .map_err(crate::messages_api::map_message_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::message_created(crate::messages_api::summary(&record)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
