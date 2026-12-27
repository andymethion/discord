use crate::auth::api::{AuthUser, ErrorBody, ErrorDetail};
use crate::files::{complete_file, create_pending_file, get_file, FileRecord};
use crate::servers::{get_server_with_role, ServerError};
use crate::AppState;
use aws_sdk_s3::presigning::PresigningConfig;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use discord_core::servers::{
    AttachmentSummary, CompleteAttachmentRequest, DownloadUrlResponse, PresignAttachmentRequest,
    PresignAttachmentResponse,
};
use std::time::Duration;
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

fn map_server_error(server_error: ServerError) -> (StatusCode, Json<ErrorBody>) {
    match server_error {
        ServerError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        ServerError::Forbidden => error(StatusCode::FORBIDDEN, "forbidden", "forbidden"),
        ServerError::ServerNotFound
        | ServerError::ChannelNotFound
        | ServerError::MemberNotFound => error(StatusCode::NOT_FOUND, "not_found", "not found"),
        ServerError::InvalidInvite => error(
            StatusCode::BAD_REQUEST,
            "invalid_invite",
            "invalid or expired invitation",
        ),
        ServerError::InviteNotFound => {
            error(StatusCode::NOT_FOUND, "not_found", "invite not found")
        }
        ServerError::Store(store_error) => {
            tracing::error!(error = %store_error, "attachment request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
        ServerError::Database(db_error) => {
            tracing::error!(error = %db_error, "attachment request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

fn summary(record: &FileRecord) -> AttachmentSummary {
    AttachmentSummary {
        id: record.id.to_string(),
        bucket: record.bucket.clone(),
        object_key: record.object_key.clone(),
        content_type: record.content_type.clone(),
        size_bytes: record.size_bytes,
        context_kind: record.context_kind.clone(),
        context_id: record.context_id.to_string(),
        message_id: record.message_id.map(|id| id.to_string()),
    }
}

fn sanitize_filename(filename: &str) -> String {
    let base = filename.rsplit('/').next().unwrap_or(filename);
    let cleaned: String = base
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    let truncated: String = trimmed.chars().take(80).collect();
    if truncated.is_empty() {
        "file".to_string()
    } else {
        truncated
    }
}

async fn channel_server_mode(
    state: &AppState,
    server_id: Uuid,
    channel_id: Uuid,
    actor_id: Uuid,
) -> ApiResult<String> {
    let membership = get_server_with_role(&state.pool, server_id, actor_id)
        .await
        .map_err(map_server_error)?;
    let channel_server_id: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
            .bind(channel_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|db_error| {
                tracing::error!(error = %db_error, "channel lookup failed");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error",
                )
            })?;
    if channel_server_id != Some(server_id) {
        return Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "channel not found",
        ));
    }
    let accessible =
        crate::servers::channel_accessible_by(&state.pool, channel_id, actor_id, &membership.role)
            .await
            .map_err(map_server_error)?;
    if !accessible {
        return Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden"));
    }
    Ok(membership.encryption_mode)
}

pub async fn presign_upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<PresignAttachmentRequest>,
) -> ApiResult<impl IntoResponse> {
    // Membership is required in both modes. On encrypted servers the client
    // encrypts the bytes itself; the uploaded object stays opaque here.
    let _mode = channel_server_mode(&state, server_id, channel_id, user.user_id).await?;
    presign_for_context(&state, user.user_id, "channel", channel_id, &request).await
}

pub async fn presign_direct_upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conversation_id): Path<Uuid>,
    Json(request): Json<PresignAttachmentRequest>,
) -> ApiResult<impl IntoResponse> {
    require_direct_participant(&state, conversation_id, user.user_id).await?;
    presign_for_context(&state, user.user_id, "direct", conversation_id, &request).await
}

pub async fn presign_group_upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path(group_id): Path<Uuid>,
    Json(request): Json<PresignAttachmentRequest>,
) -> ApiResult<impl IntoResponse> {
    require_group_participant(&state, group_id, user.user_id).await?;
    presign_for_context(&state, user.user_id, "group", group_id, &request).await
}

async fn require_direct_participant(
    state: &AppState,
    conversation_id: Uuid,
    actor_id: Uuid,
) -> ApiResult<()> {
    let pair: Option<(Uuid, Uuid)> =
        sqlx::query_as("SELECT user_a_id, user_b_id FROM direct_conversations WHERE id = $1")
            .bind(conversation_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|db_error| {
                tracing::error!(error = %db_error, "direct participant check failed");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error",
                )
            })?;
    match pair {
        None => Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "conversation not found",
        )),
        Some((a, b)) if a == actor_id || b == actor_id => Ok(()),
        Some(_) => Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden")),
    }
}

async fn require_group_participant(
    state: &AppState,
    group_id: Uuid,
    actor_id: Uuid,
) -> ApiResult<()> {
    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM group_conversations WHERE id = $1")
            .bind(group_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|db_error| {
                tracing::error!(error = %db_error, "group lookup failed");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error",
                )
            })?;
    if exists.is_none() {
        return Err(error(StatusCode::NOT_FOUND, "not_found", "group not found"));
    }
    let member: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM group_participants WHERE conversation_id = $1 AND user_id = $2",
    )
    .bind(group_id)
    .bind(actor_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "group participant check failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;
    if member.is_some() {
        Ok(())
    } else {
        Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden"))
    }
}

pub(crate) async fn presign_for_context(
    state: &AppState,
    user_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
    request: &PresignAttachmentRequest,
) -> ApiResult<(StatusCode, Json<PresignAttachmentResponse>)> {
    if request.size_bytes <= 0 || request.size_bytes > 100 * 1024 * 1024 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "size_bytes must be between 1 and 104857600",
        ));
    }
    if request.content_type.trim().is_empty() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "content_type must not be empty",
        ));
    }
    let Some(s3) = &state.s3 else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "object storage is not configured",
        ));
    };

    let file_id = Uuid::now_v7();
    let object_key = format!("uploads/{file_id}/{}", sanitize_filename(&request.filename));
    let record = create_pending_file(
        &state.pool,
        file_id,
        user_id,
        &state.config.s3_bucket,
        &object_key,
        request.content_type.trim(),
        request.size_bytes,
        context_kind,
        context_id,
    )
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "create pending file failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;

    let presigned = s3
        .put_object()
        .bucket(&record.bucket)
        .key(&record.object_key)
        .content_type(&request.content_type)
        .presigned(
            PresigningConfig::builder()
                .expires_in(Duration::from_secs(900))
                .build()
                .map_err(|_| {
                    error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal_error",
                        "internal server error",
                    )
                })?,
        )
        .await
        .map_err(|s3_error| {
            tracing::error!(error = %s3_error, "presign upload failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    Ok((
        StatusCode::CREATED,
        Json(PresignAttachmentResponse {
            file_id: record.id.to_string(),
            upload_url: presigned.uri().to_string(),
            object_key: record.object_key.clone(),
            expires_in: 900,
        }),
    ))
}

pub async fn complete_upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path((server_id, channel_id, file_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(request): Json<CompleteAttachmentRequest>,
) -> ApiResult<Json<AttachmentSummary>> {
    channel_server_mode(&state, server_id, channel_id, user.user_id).await?;
    complete_for_context(
        &state,
        user.user_id,
        file_id,
        "channel",
        channel_id,
        &request,
    )
    .await
}

pub async fn complete_direct_upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path((conversation_id, file_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<CompleteAttachmentRequest>,
) -> ApiResult<Json<AttachmentSummary>> {
    require_direct_participant(&state, conversation_id, user.user_id).await?;
    complete_for_context(
        &state,
        user.user_id,
        file_id,
        "direct",
        conversation_id,
        &request,
    )
    .await
}

pub async fn complete_group_upload(
    State(state): State<AppState>,
    user: AuthUser,
    Path((group_id, file_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<CompleteAttachmentRequest>,
) -> ApiResult<Json<AttachmentSummary>> {
    require_group_participant(&state, group_id, user.user_id).await?;
    complete_for_context(&state, user.user_id, file_id, "group", group_id, &request).await
}

async fn complete_for_context(
    state: &AppState,
    user_id: Uuid,
    file_id: Uuid,
    context_kind: &str,
    context_id: Uuid,
    request: &CompleteAttachmentRequest,
) -> ApiResult<Json<AttachmentSummary>> {
    if let Some(checksum) = &request.checksum_sha256 {
        let valid = checksum.len() == 64 && checksum.chars().all(|ch| ch.is_ascii_hexdigit());
        if !valid {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "validation_failed",
                "checksum_sha256 must be 64 hex characters",
            ));
        }
    }

    let record = get_file(&state.pool, file_id).await.map_err(|db_error| {
        tracing::error!(error = %db_error, "load file failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;
    let Some(record) = record else {
        return Err(error(StatusCode::NOT_FOUND, "not_found", "file not found"));
    };
    if record.uploader_id != user_id
        || record.context_kind != context_kind
        || record.context_id != context_id
    {
        return Err(error(StatusCode::NOT_FOUND, "not_found", "file not found"));
    }

    let Some(s3) = &state.s3 else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "object storage is not configured",
        ));
    };
    let head = s3
        .head_object()
        .bucket(&record.bucket)
        .key(&record.object_key)
        .send()
        .await
        .map_err(|s3_error| {
            tracing::error!(error = %s3_error, "head object failed");
            error(
                StatusCode::BAD_REQUEST,
                "validation_failed",
                "object was not uploaded yet",
            )
        })?;

    let completed = complete_file(
        &state.pool,
        file_id,
        head.content_length().unwrap_or_default(),
        head.content_type(),
        request.checksum_sha256.as_deref(),
    )
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "complete file failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;

    Ok(Json(summary(&completed)))
}

async fn can_access_file(state: &AppState, record: &FileRecord, actor_id: Uuid) -> ApiResult<()> {
    let internal = |db_error: sqlx::Error| {
        tracing::error!(error = %db_error, "file access check failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    };
    let allowed = match record.context_kind.as_str() {
        "channel" => {
            let server_id: Option<Uuid> =
                sqlx::query_scalar("SELECT server_id FROM channels WHERE id = $1")
                    .bind(record.context_id)
                    .fetch_optional(&state.pool)
                    .await
                    .map_err(internal)?;
            match server_id {
                Some(server_id) => {
                    get_server_with_role(&state.pool, server_id, actor_id)
                        .await
                        .map_err(map_server_error_ref)?
                        .id
                        == server_id
                }
                None => {
                    return Err(error(StatusCode::NOT_FOUND, "not_found", "file not found"));
                }
            }
        }
        "direct" => {
            let row: Option<(Uuid, Uuid)> = sqlx::query_as(
                "SELECT user_a_id, user_b_id FROM direct_conversations WHERE id = $1",
            )
            .bind(record.context_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal)?;
            row.is_some_and(|(a, b)| a == actor_id || b == actor_id)
        }
        "group" => {
            let member: Option<Uuid> = sqlx::query_scalar(
                "SELECT user_id FROM group_participants WHERE conversation_id = $1 AND user_id = $2",
            )
            .bind(record.context_id)
            .bind(actor_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal)?;
            member.is_some()
        }
        "avatar" => {
            if record.context_id == actor_id {
                true
            } else {
                sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM server_members a JOIN server_members b ON a.server_id = b.server_id WHERE a.user_id = $1 AND b.user_id = $2)",
                )
                .bind(record.context_id)
                .bind(actor_id)
                .fetch_one(&state.pool)
                .await
                .map_err(internal)?
            }
        }
        "server" => get_server_with_role(&state.pool, record.context_id, actor_id)
            .await
            .is_ok(),
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(error(StatusCode::FORBIDDEN, "forbidden", "forbidden"))
    }
}

fn map_server_error_ref(server_error: ServerError) -> (StatusCode, Json<ErrorBody>) {
    map_server_error(server_error)
}

pub async fn download_url(
    State(state): State<AppState>,
    user: AuthUser,
    Path(file_id): Path<Uuid>,
) -> ApiResult<Json<DownloadUrlResponse>> {
    let record = get_file(&state.pool, file_id).await.map_err(|db_error| {
        tracing::error!(error = %db_error, "load file failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;
    let Some(record) = record else {
        return Err(error(StatusCode::NOT_FOUND, "not_found", "file not found"));
    };
    can_access_file(&state, &record, user.user_id).await?;

    let Some(s3) = &state.s3 else {
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "store_unavailable",
            "object storage is not configured",
        ));
    };
    let presigned = s3
        .get_object()
        .bucket(&record.bucket)
        .key(&record.object_key)
        .presigned(
            PresigningConfig::builder()
                .expires_in(Duration::from_secs(900))
                .build()
                .map_err(|_| {
                    error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal_error",
                        "internal server error",
                    )
                })?,
        )
        .await
        .map_err(|s3_error| {
            tracing::error!(error = %s3_error, "presign download failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    Ok(Json(DownloadUrlResponse {
        download_url: presigned.uri().to_string(),
        expires_in: 900,
    }))
}
