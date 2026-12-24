use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::reactions::{add_reaction, list_reactions_for_context, remove_reaction, ReactionError};
use crate::read_positions_api::require_context_access;
use crate::AppState;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use discord_core::reactions::{AddReactionRequest, ReactionSummary};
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

fn map_reaction_error(reaction_error: ReactionError) -> (StatusCode, Json<ErrorBody>) {
    match reaction_error {
        ReactionError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        ReactionError::Database(db_error) => {
            tracing::error!(error = %db_error, "reaction request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

fn parse_uuid(raw: &str, field: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(raw).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            format!("{field} must be a UUID"),
        )
    })
}

pub async fn add_reaction_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<AddReactionRequest>,
) -> ApiResult<(StatusCode, Json<ReactionSummary>)> {
    let context_id = parse_uuid(&request.context_id, "context_id")?;
    let message_id = parse_uuid(&request.message_id, "message_id")?;
    require_context_access(&state, user.user_id, &request.context_kind, context_id).await?;

    let record = add_reaction(
        &state.pool,
        user.user_id,
        &request.context_kind,
        context_id,
        message_id,
        &request.emoji,
    )
    .await
    .map_err(map_reaction_error)?;

    Ok((
        StatusCode::CREATED,
        Json(ReactionSummary {
            user_id: record.user_id.to_string(),
            message_id: record.message_id.to_string(),
            emoji: record.emoji,
        }),
    ))
}

pub async fn remove_reaction_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<AddReactionRequest>,
) -> ApiResult<StatusCode> {
    let context_id = parse_uuid(&request.context_id, "context_id")?;
    let message_id = parse_uuid(&request.message_id, "message_id")?;
    require_context_access(&state, user.user_id, &request.context_kind, context_id).await?;

    remove_reaction(
        &state.pool,
        user.user_id,
        &request.context_kind,
        context_id,
        message_id,
        &request.emoji,
    )
    .await
    .map_err(map_reaction_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
pub struct ReactionsQuery {
    pub context_kind: String,
    pub context_id: String,
}

pub async fn list_reactions_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ReactionsQuery>,
) -> ApiResult<Json<Vec<ReactionSummary>>> {
    let context_id = parse_uuid(&query.context_id, "context_id")?;
    require_context_access(&state, user.user_id, &query.context_kind, context_id).await?;

    let records = list_reactions_for_context(&state.pool, &query.context_kind, context_id)
        .await
        .map_err(map_reaction_error)?;

    Ok(Json(
        records
            .into_iter()
            .map(|record| ReactionSummary {
                user_id: record.user_id.to_string(),
                message_id: record.message_id.to_string(),
                emoji: record.emoji,
            })
            .collect(),
    ))
}
