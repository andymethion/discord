use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::search_index::search_messages_in_channels;
use crate::servers::{channel_accessible_by, get_server_with_role, ServerError};
use crate::AppState;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use discord_core::search::SearchHitSummary;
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

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
}

pub async fn backfill_search_handler(
    State(state): State<AppState>,
    user: AuthUser,
    axum::extract::Path(server_id): axum::extract::Path<Uuid>,
) -> ApiResult<Json<discord_core::search::SearchBackfillSummary>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let indexed = crate::search_index::backfill_server_search_index(
        &state.pool,
        scylla,
        server_id,
        user.user_id,
    )
    .await
    .map_err(|backfill_error| match backfill_error {
        crate::search_index::BackfillError::Forbidden => {
            error(StatusCode::FORBIDDEN, "forbidden", "forbidden")
        }
        crate::search_index::BackfillError::Database(db_error) => {
            tracing::error!(error = %db_error, "search backfill failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        crate::search_index::BackfillError::Store(message) => {
            tracing::error!(error = %message, "search backfill store failed");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "store_unavailable",
                "message store request failed",
            )
        }
    })?;
    Ok(Json(discord_core::search::SearchBackfillSummary {
        indexed,
    }))
}

pub async fn search_server_handler(
    State(state): State<AppState>,
    user: AuthUser,
    axum::extract::Path(server_id): axum::extract::Path<Uuid>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<Vec<SearchHitSummary>>> {
    let term = query.q.unwrap_or_default();
    if term.trim().is_empty() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "q must not be empty",
        ));
    }

    let membership = get_server_with_role(&state.pool, server_id, user.user_id)
        .await
        .map_err(|server_error| match server_error {
            ServerError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
            ServerError::Database(db_error) => {
                tracing::error!(error = %db_error, "search membership lookup failed");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error",
                )
            }
            other => {
                tracing::error!(error = %other, "search membership lookup failed");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error",
                )
            }
        })?;

    // Encrypted servers never expose indexed plaintext.
    if membership.encryption_mode == "encrypted" {
        return Ok(Json(Vec::new()));
    }

    let channels: Vec<(Uuid,)> =
        sqlx::query_as("SELECT id FROM channels WHERE server_id = $1 ORDER BY position, id")
            .bind(server_id)
            .fetch_all(&state.pool)
            .await
            .map_err(|db_error| {
                tracing::error!(error = %db_error, "search channel list failed");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error",
                )
            })?;

    let mut accessible_ids = Vec::new();
    for (channel_id,) in channels {
        let accessible =
            channel_accessible_by(&state.pool, channel_id, user.user_id, &membership.role)
                .await
                .map_err(|db_error| {
                    tracing::error!(error = %db_error, "search channel access failed");
                    error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal_error",
                        "internal server error",
                    )
                })?;
        if accessible {
            accessible_ids.push(channel_id);
        }
    }

    let hits = search_messages_in_channels(
        &state.pool,
        server_id,
        &accessible_ids,
        term.trim(),
        query.limit.unwrap_or(50),
    )
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "search failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;

    Ok(Json(
        hits.into_iter()
            .map(|hit| SearchHitSummary {
                message_id: hit.message_id.to_string(),
                channel_id: hit.channel_id.to_string(),
                channel_name: hit.channel_name,
                author_id: hit.author_id.to_string(),
                author_display_name: hit.author_display_name,
                body: hit.body,
                created_at_ms: hit.created_at_ms,
            })
            .collect(),
    ))
}
