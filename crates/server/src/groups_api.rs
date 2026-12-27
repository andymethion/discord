use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::groups::{
    add_group_member, create_group_conversation, list_group_commits, list_group_participants,
    list_groups_for_user, list_pending_group_welcomes, mark_group_welcome_consumed,
    remove_group_member, store_group_commit, store_group_welcome, GroupConversationRecord,
    GroupError,
};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use discord_core::conversations::CommitSummary;
use discord_core::groups::{
    AddGroupMemberRequest, CreateGroupRequest, EditGroupMessageRequest, GroupSummary,
    GroupWelcomeSummary, StoreGroupWelcomeRequest,
};
use discord_core::servers::MemberSummary;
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

fn map_group_error(group_error: GroupError) -> (StatusCode, Json<ErrorBody>) {
    match group_error {
        GroupError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        GroupError::NotFound => error(StatusCode::NOT_FOUND, "not_found", "group not found"),
        GroupError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        GroupError::Store(store_error) => {
            tracing::error!(error = %store_error, "group message store request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        GroupError::Database(db_error) => {
            tracing::error!(error = %db_error, "group request failed");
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

fn summary(record: &GroupConversationRecord, participant_count: usize) -> GroupSummary {
    GroupSummary {
        id: record.id.to_string(),
        name: record.name.clone(),
        created_by: record.created_by.to_string(),
        participant_count,
    }
}

pub async fn create_group(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<CreateGroupRequest>,
) -> ApiResult<impl IntoResponse> {
    let mut member_ids = Vec::new();
    for raw in &request.member_ids {
        member_ids.push(parse_uuid(raw, "member_ids")?);
    }
    let group = create_group_conversation(&state.pool, user.user_id, &request.name, &member_ids)
        .await
        .map_err(map_group_error)?;
    let participants = list_group_participants(&state.pool, group.id, user.user_id)
        .await
        .map_err(map_group_error)?;
    Ok((
        StatusCode::CREATED,
        Json(summary(&group, participants.len())),
    ))
}

pub async fn list_groups(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<GroupSummary>>> {
    let groups = list_groups_for_user(&state.pool, user.user_id)
        .await
        .map_err(map_group_error)?;
    Ok(Json(
        groups
            .into_iter()
            .map(|group| GroupSummary {
                id: group.id.to_string(),
                name: group.name,
                created_by: group.created_by.to_string(),
                participant_count: group.participant_count.max(0) as usize,
            })
            .collect(),
    ))
}

pub async fn list_members(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
) -> ApiResult<Json<Vec<MemberSummary>>> {
    let participants = list_group_participants(&state.pool, group_id, user.user_id)
        .await
        .map_err(map_group_error)?;
    Ok(Json(
        participants
            .into_iter()
            .map(|participant| MemberSummary {
                user_id: participant.user_id.to_string(),
                username: participant.username,
                display_name: participant.display_name,
                role: "member".to_string(),
                status_text: participant.status_text.clone(),
                avatar_file_id: participant.avatar_file_id.map(|id| id.to_string()),
                timeout_until_ms: None,
                color: None,
            })
            .collect(),
    ))
}

pub async fn add_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    Json(request): Json<AddGroupMemberRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let new_member_id = parse_uuid(&request.user_id, "user_id")?;
    add_group_member(&state.pool, group_id, user.user_id, new_member_id)
        .await
        .map_err(map_group_error)?;
    Ok(Json(serde_json::json!({
        "conversation_id": group_id.to_string(),
        "user_id": new_member_id.to_string(),
    })))
}

pub async fn close_group(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    crate::groups::hide_group_conversation(&state.pool, group_id, user.user_id)
        .await
        .map_err(map_group_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn pin_group_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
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
    let record =
        crate::servers::pin_group_message(&state.pool, scylla, group_id, message_id, user.user_id)
            .await
            .map_err(crate::servers_api::map_server_error)?;
    Ok((
        StatusCode::CREATED,
        Json(crate::servers_api::pinned_summary(&record)),
    ))
}

pub async fn unpin_group_message_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((group_id, message_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::servers::unpin_group_message(&state.pool, group_id, message_id, user.user_id)
        .await
        .map_err(crate::servers_api::map_server_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_group_pins_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
) -> ApiResult<Json<Vec<discord_core::servers::PinnedMessageSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let records = crate::servers::list_group_pins(&state.pool, scylla, group_id, user.user_id)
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

pub async fn rename_group(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    Json(request): Json<discord_core::groups::UpdateGroupRequest>,
) -> ApiResult<Json<discord_core::groups::GroupSummary>> {
    let group = crate::groups::rename_group_conversation(
        &state.pool,
        group_id,
        user.user_id,
        &request.name,
    )
    .await
    .map_err(map_group_error)?;
    Ok(Json(discord_core::groups::GroupSummary {
        id: group.id.to_string(),
        name: group.name.clone(),
        created_by: group.created_by.to_string(),
        participant_count: group.participant_count.max(0) as usize,
    }))
}

pub async fn remove_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path((group_id, target_user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    remove_group_member(&state.pool, group_id, user.user_id, target_user_id)
        .await
        .map_err(map_group_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn store_welcome(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    Json(request): Json<StoreGroupWelcomeRequest>,
) -> ApiResult<impl IntoResponse> {
    let recipient_user_id = parse_uuid(&request.recipient_user_id, "recipient_user_id")?;
    let welcome_bytes = decode_b64(&request.welcome_b64, "welcome_b64")?;
    let commit_bytes = decode_b64(&request.commit_b64, "commit_b64")?;

    let record = store_group_welcome(
        &state.pool,
        group_id,
        user.user_id,
        recipient_user_id,
        &welcome_bytes,
        &commit_bytes,
    )
    .await
    .map_err(map_group_error)?;

    Ok((
        StatusCode::CREATED,
        Json(GroupWelcomeSummary {
            id: record.id.to_string(),
            conversation_id: record.conversation_id.to_string(),
            sender_user_id: record.sender_user_id.to_string(),
            welcome_b64: STANDARD.encode(&record.welcome_bytes),
            commit_b64: STANDARD.encode(&record.commit_bytes),
        }),
    ))
}

pub async fn list_pending_welcomes(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<GroupWelcomeSummary>>> {
    let welcomes = list_pending_group_welcomes(&state.pool, user.user_id)
        .await
        .map_err(map_group_error)?;
    Ok(Json(
        welcomes
            .into_iter()
            .map(|welcome| GroupWelcomeSummary {
                id: welcome.id.to_string(),
                conversation_id: welcome.conversation_id.to_string(),
                sender_user_id: welcome.sender_user_id.to_string(),
                welcome_b64: STANDARD.encode(&welcome.welcome_bytes),
                commit_b64: STANDARD.encode(&welcome.commit_bytes),
            })
            .collect(),
    ))
}

pub async fn mark_welcome_consumed(
    State(state): State<AppState>,
    user: AuthUser,
    Path(welcome_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let consumed = mark_group_welcome_consumed(&state.pool, welcome_id, user.user_id)
        .await
        .map_err(map_group_error)?;
    if !consumed {
        return Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "welcome not found",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn store_commit(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    Json(request): Json<discord_core::conversations::StoreCommitRequest>,
) -> ApiResult<impl IntoResponse> {
    let commit_bytes = decode_b64(&request.commit_b64, "commit_b64")?;
    let record = store_group_commit(&state.pool, group_id, user.user_id, &commit_bytes)
        .await
        .map_err(map_group_error)?;
    Ok((
        StatusCode::CREATED,
        Json(CommitSummary {
            id: record.id.to_string(),
            conversation_id: record.conversation_id.to_string(),
            sender_user_id: record.sender_user_id.to_string(),
            commit_b64: STANDARD.encode(&record.commit_bytes),
        }),
    ))
}

fn group_message_summary(
    record: &crate::groups::GroupMessageRecord,
) -> discord_core::groups::GroupMessageSummary {
    discord_core::groups::GroupMessageSummary {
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

pub async fn send_group_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    Json(request): Json<discord_core::groups::SendGroupMessageRequest>,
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
    let record = crate::groups::send_group_message(
        &state.pool,
        scylla,
        group_id,
        user.user_id,
        &ciphertext,
        &attachment_ids,
        reply_to_id,
    )
    .await
    .map_err(map_group_error)?;
    let summary = group_message_summary(&record);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::group_message_created(summary.clone()),
    )
    .await;
    Ok((StatusCode::CREATED, Json(summary)))
}

pub async fn edit_group_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path((group_id, message_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<EditGroupMessageRequest>,
) -> ApiResult<Json<discord_core::groups::GroupMessageSummary>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let ciphertext = decode_b64(&request.ciphertext_b64, "ciphertext_b64")?;
    let record = crate::groups::edit_group_message(
        &state.pool,
        scylla,
        group_id,
        user.user_id,
        message_id,
        &ciphertext,
    )
    .await
    .map_err(map_group_error)?;
    let summary = group_message_summary(&record);
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::group_message_updated(summary.clone()),
    )
    .await;
    Ok(Json(summary))
}

pub async fn delete_group_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path((group_id, message_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let record = crate::groups::delete_group_message(
        &state.pool,
        scylla,
        group_id,
        user.user_id,
        message_id,
    )
    .await
    .map_err(map_group_error)?;
    crate::realtime::publish_event(
        &state,
        crate::realtime::RealtimeEvent::group_message_deleted(group_message_summary(&record)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, serde::Deserialize)]
pub struct GroupHistoryQuery {
    pub limit: Option<u32>,
    pub before: Option<i64>,
}

pub async fn list_group_messages(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    axum::extract::Query(query): axum::extract::Query<GroupHistoryQuery>,
) -> ApiResult<Json<Vec<discord_core::groups::GroupMessageSummary>>> {
    let Some(scylla) = state.scylla.as_deref() else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "message store is not connected",
        ));
    };
    let messages = crate::groups::list_group_messages(
        &state.pool,
        scylla,
        group_id,
        user.user_id,
        query.limit.unwrap_or(50),
        query.before,
    )
    .await
    .map_err(map_group_error)?;
    Ok(Json(messages.iter().map(group_message_summary).collect()))
}

pub async fn list_commits(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
) -> ApiResult<Json<Vec<CommitSummary>>> {
    let commits = list_group_commits(&state.pool, group_id, user.user_id)
        .await
        .map_err(map_group_error)?;
    Ok(Json(
        commits
            .into_iter()
            .map(|commit| CommitSummary {
                id: commit.id.to_string(),
                conversation_id: commit.conversation_id.to_string(),
                sender_user_id: commit.sender_user_id.to_string(),
                commit_b64: STANDARD.encode(&commit.commit_bytes),
            })
            .collect(),
    ))
}
