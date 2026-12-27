use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use discord_core::auth::{FriendRequestSummary, SendFriendRequestRequest, UserSummary};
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

pub enum FriendsError {
    Validation {
        field: &'static str,
        message: String,
    },
    Forbidden,
    NotFound,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for FriendsError {
    fn from(error: sqlx::Error) -> Self {
        FriendsError::Database(error)
    }
}

fn map_error(err: FriendsError) -> (StatusCode, Json<ErrorBody>) {
    match err {
        FriendsError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        FriendsError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        FriendsError::NotFound => error(StatusCode::NOT_FOUND, "not_found", "not found"),
        FriendsError::Database(db_error) => {
            tracing::error!(error = %db_error, "friend request operation failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct FriendUserRow {
    id: Uuid,
    email: String,
    username: String,
    display_name: String,
    avatar_file_id: Option<Uuid>,
}

fn user_summary(row: FriendUserRow) -> UserSummary {
    UserSummary {
        id: row.id.to_string(),
        email: row.email,
        username: row.username,
        display_name: row.display_name,
        avatar_file_id: row.avatar_file_id.map(|id| id.to_string()),
    }
}

async fn load_user(pool: &PgPool, user_id: Uuid) -> Result<Option<UserSummary>, FriendsError> {
    let row: Option<FriendUserRow> = sqlx::query_as(
        "SELECT id, email, username, display_name, avatar_file_id FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(user_summary))
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct RequestRow {
    id: Uuid,
    status: String,
    created_at_ms: i64,
    user_id: Uuid,
    email: String,
    username: String,
    display_name: String,
    avatar_file_id: Option<Uuid>,
}

fn request_summary(row: RequestRow, direction: &str) -> FriendRequestSummary {
    FriendRequestSummary {
        id: row.id.to_string(),
        direction: direction.to_string(),
        user: UserSummary {
            id: row.user_id.to_string(),
            email: row.email,
            username: row.username,
            display_name: row.display_name,
            avatar_file_id: row.avatar_file_id.map(|id| id.to_string()),
        },
        created_at_ms: row.created_at_ms,
    }
}

async fn send_friend_request(
    pool: &PgPool,
    me: Uuid,
    target_id: Uuid,
) -> Result<FriendRequestSummary, FriendsError> {
    if me == target_id {
        return Err(FriendsError::Validation {
            field: "user_id",
            message: "cannot send a friend request to yourself".to_string(),
        });
    }
    let Some(target_user) = load_user(pool, target_id).await? else {
        return Err(FriendsError::Validation {
            field: "user_id",
            message: "user not found".to_string(),
        });
    };
    sqlx::query(
        "INSERT INTO friend_requests (requester_id, target_id) VALUES ($1, $2) ON CONFLICT (requester_id, target_id) DO NOTHING",
    )
    .bind(me)
    .bind(target_id)
    .execute(pool)
    .await?;
    let reverse: Option<Uuid> = sqlx::query_scalar(
        "UPDATE friend_requests SET status = 'accepted', updated_at = now() WHERE requester_id = $1 AND target_id = $2 AND status = 'pending' RETURNING id",
    )
    .bind(target_id)
    .bind(me)
    .fetch_optional(pool)
    .await?;
    if let Some(id) = reverse {
        return Ok(FriendRequestSummary {
            id: id.to_string(),
            direction: "outgoing".to_string(),
            user: target_user,
            created_at_ms: 0,
        });
    }
    let row: RequestRow = sqlx::query_as(
        "SELECT fr.id, fr.status, (extract(epoch from fr.created_at) * 1000)::bigint AS created_at_ms, u.id AS user_id, u.email, u.username, u.display_name, u.avatar_file_id FROM friend_requests fr JOIN users u ON u.id = fr.target_id WHERE fr.requester_id = $1 AND fr.target_id = $2",
    )
    .bind(me)
    .bind(target_id)
    .fetch_one(pool)
    .await?;
    Ok(request_summary(row, "outgoing"))
}

async fn list_friend_requests(
    pool: &PgPool,
    me: Uuid,
    incoming: bool,
) -> Result<Vec<FriendRequestSummary>, FriendsError> {
    let (sql, direction) = if incoming {
        (
            "SELECT fr.id, fr.status, (extract(epoch from fr.created_at) * 1000)::bigint AS created_at_ms, u.id AS user_id, u.email, u.username, u.display_name, u.avatar_file_id FROM friend_requests fr JOIN users u ON u.id = fr.requester_id WHERE fr.target_id = $1 AND fr.status = 'pending' ORDER BY fr.created_at DESC",
            "incoming",
        )
    } else {
        (
            "SELECT fr.id, fr.status, (extract(epoch from fr.created_at) * 1000)::bigint AS created_at_ms, u.id AS user_id, u.email, u.username, u.display_name, u.avatar_file_id FROM friend_requests fr JOIN users u ON u.id = fr.target_id WHERE fr.requester_id = $1 AND fr.status = 'pending' ORDER BY fr.created_at DESC",
            "outgoing",
        )
    };
    let rows: Vec<RequestRow> = sqlx::query_as(sql).bind(me).fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|row| request_summary(row, direction))
        .collect())
}

async fn list_friends(pool: &PgPool, me: Uuid) -> Result<Vec<UserSummary>, FriendsError> {
    let rows: Vec<FriendUserRow> = sqlx::query_as(
        "SELECT u.id, u.email, u.username, u.display_name, u.avatar_file_id FROM friend_requests fr JOIN users u ON u.id = CASE WHEN fr.requester_id = $1 THEN fr.target_id ELSE fr.requester_id END WHERE fr.status = 'accepted' AND (fr.requester_id = $1 OR fr.target_id = $1) ORDER BY u.display_name, u.username",
    )
    .bind(me)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(user_summary).collect())
}

async fn respond_friend_request(
    pool: &PgPool,
    me: Uuid,
    request_id: Uuid,
    accept: bool,
) -> Result<(), FriendsError> {
    let existing: Option<(Uuid, String)> =
        sqlx::query_as("SELECT target_id, status FROM friend_requests WHERE id = $1")
            .bind(request_id)
            .fetch_optional(pool)
            .await?;
    let Some((target_id, status)) = existing else {
        return Err(FriendsError::NotFound);
    };
    if target_id != me {
        return Err(FriendsError::Forbidden);
    }
    if status != "pending" {
        return Err(FriendsError::Validation {
            field: "status",
            message: "friend request is not pending".to_string(),
        });
    }
    let new_status = if accept { "accepted" } else { "declined" };
    sqlx::query(
        "UPDATE friend_requests SET status = $3, updated_at = now() WHERE id = $1 AND target_id = $2",
    )
    .bind(request_id)
    .bind(me)
    .bind(new_status)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn send_friend_request_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<SendFriendRequestRequest>,
) -> ApiResult<Json<FriendRequestSummary>> {
    let target_id = Uuid::parse_str(&request.user_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "user_id must be a valid user id",
        )
    })?;
    let summary = send_friend_request(&state.pool, user.user_id, target_id)
        .await
        .map_err(map_error)?;
    Ok(Json(summary))
}

pub async fn list_friend_requests_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Json<Vec<FriendRequestSummary>>> {
    let incoming = params.get("direction").map(String::as_str) != Some("outgoing");
    let requests = list_friend_requests(&state.pool, user.user_id, incoming)
        .await
        .map_err(map_error)?;
    Ok(Json(requests))
}

pub async fn list_friends_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<UserSummary>>> {
    let friends = list_friends(&state.pool, user.user_id)
        .await
        .map_err(map_error)?;
    Ok(Json(friends))
}

pub async fn accept_friend_request_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(request_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    respond_friend_request(&state.pool, user.user_id, request_id, true)
        .await
        .map_err(map_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn decline_friend_request_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(request_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    respond_friend_request(&state.pool, user.user_id, request_id, false)
        .await
        .map_err(map_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
