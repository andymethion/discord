use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::read_positions::{list_read_positions, mark_read, unread_counts};
use crate::AppState;
use axum::{extract::State, http::StatusCode, Json};
use discord_core::read_positions::{MarkReadRequest, ReadPositionSummary, UnreadCountSummary};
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

fn internal(message: &str) -> (StatusCode, Json<ErrorBody>) {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
        message.to_string(),
    )
}

pub(crate) async fn require_context_access(
    state: &AppState,
    user_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
) -> ApiResult<()> {
    match context_kind {
        "channel" => {
            let server_id: Option<Uuid> =
                sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
                    .bind(context_id)
                    .fetch_optional(&state.pool)
                    .await
                    .map_err(|db_error| {
                        tracing::error!(error = %db_error, "channel lookup failed");
                        internal("internal server error")
                    })?;
            let Some(server_id) = server_id else {
                return Err(error(
                    StatusCode::NOT_FOUND,
                    "not_found",
                    "channel not found",
                ));
            };
            crate::servers::get_server_with_role(&state.pool, server_id, user_id)
                .await
                .map_err(|server_error| match server_error {
                    crate::servers::ServerError::Forbidden => {
                        error(StatusCode::FORBIDDEN, "forbidden", "forbidden")
                    }
                    crate::servers::ServerError::Database(db_error) => {
                        tracing::error!(error = %db_error, "membership lookup failed");
                        internal("internal server error")
                    }
                    other => {
                        tracing::error!(error = %other, "membership lookup failed");
                        internal("internal server error")
                    }
                })?;
            let membership = crate::servers::get_server_with_role(&state.pool, server_id, user_id)
                .await
                .map_err(|_| internal("internal server error"))?;
            let accessible = crate::servers::channel_accessible_by(
                &state.pool,
                context_id,
                user_id,
                &membership.role,
            )
            .await
            .map_err(|_| internal("internal server error"))?;
            if !accessible {
                return Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden"));
            }
            Ok(())
        }
        "direct" => {
            let pair: Option<(Uuid, Uuid)> = sqlx::query_as(
                "SELECT user_a_id, user_b_id FROM direct_conversations WHERE id = $1",
            )
            .bind(context_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|db_error| {
                tracing::error!(error = %db_error, "direct lookup failed");
                internal("internal server error")
            })?;
            match pair {
                None => Err(error(
                    StatusCode::NOT_FOUND,
                    "not_found",
                    "conversation not found",
                )),
                Some((a, b)) if a == user_id || b == user_id => Ok(()),
                Some(_) => Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden")),
            }
        }
        "group" => {
            let exists: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM group_conversations WHERE id = $1")
                    .bind(context_id)
                    .fetch_optional(&state.pool)
                    .await
                    .map_err(|db_error| {
                        tracing::error!(error = %db_error, "group lookup failed");
                        internal("internal server error")
                    })?;
            if exists.is_none() {
                return Err(error(StatusCode::NOT_FOUND, "not_found", "group not found"));
            }
            let member: Option<Uuid> = sqlx::query_scalar(
                "SELECT user_id FROM group_participants WHERE conversation_id = $1 AND user_id = $2",
            )
            .bind(context_id)
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|db_error| {
                tracing::error!(error = %db_error, "group participant check failed");
                internal("internal server error")
            })?;
            if member.is_some() {
                Ok(())
            } else {
                Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden"))
            }
        }
        _ => Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "context_kind must be one of channel, direct, group",
        )),
    }
}

pub async fn mark_read_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<MarkReadRequest>,
) -> ApiResult<Json<ReadPositionSummary>> {
    let context_id = Uuid::parse_str(&request.context_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "context_id must be a UUID",
        )
    })?;
    if request.last_read_at_ms < 0 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "last_read_at_ms must be >= 0",
        ));
    }
    require_context_access(&state, user.user_id, &request.context_kind, context_id).await?;

    mark_read(
        &state.pool,
        user.user_id,
        &request.context_kind,
        context_id,
        request.last_read_at_ms,
    )
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "mark read failed");
        internal("internal server error")
    })?;

    let stored = crate::read_positions::get_read_position(
        &state.pool,
        user.user_id,
        &request.context_kind,
        context_id,
    )
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "load read position failed");
        internal("internal server error")
    })?
    .unwrap_or(request.last_read_at_ms);

    Ok(Json(ReadPositionSummary {
        context_kind: request.context_kind.clone(),
        context_id: context_id.to_string(),
        last_read_at_ms: stored,
    }))
}

pub async fn list_read_positions_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<ReadPositionSummary>>> {
    let positions = list_read_positions(&state.pool, user.user_id)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "list read positions failed");
            internal("internal server error")
        })?;
    Ok(Json(
        positions
            .into_iter()
            .map(|record| ReadPositionSummary {
                context_kind: record.context_kind,
                context_id: record.context_id.to_string(),
                last_read_at_ms: record.last_read_at_ms,
            })
            .collect(),
    ))
}

pub async fn unread_counters_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<UnreadCountSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let counts = unread_counts(&state.pool, scylla, user.user_id)
        .await
        .map_err(|store_error| {
            tracing::error!(error = %store_error, "unread counters failed");
            internal("internal server error")
        })?;
    Ok(Json(
        counts
            .into_iter()
            .map(|count| UnreadCountSummary {
                context_kind: count.context_kind,
                context_id: count.context_id.to_string(),
                server_id: count.server_id.map(|id| id.to_string()),
                unread_count: count.unread_count,
            })
            .collect(),
    ))
}
