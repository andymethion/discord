use super::sessions::{
    logout as revoke_session, refresh as refresh_session, sign_in, start_session,
    verify_access_token, TokenPair,
};
use super::users::{find_user_summary, register_user, update_display_name, AuthError, NewUser};
use crate::AppState;
use axum::{
    extract::{FromRequestParts, Path, State},
    http::{header, request::Parts, StatusCode},
    response::IntoResponse,
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use discord_core::auth::{
    AuthResponse, CompleteAvatarRequest, DeviceSummary, KeyPackageResponse, LoginRequest,
    LogoutRequest, PublishKeyPackageRequest, RecoveryVaultResponse, RefreshRequest,
    RegisterDeviceRequest, RegisterRequest, SetRecoveryVaultRequest, SetStatusRequest,
    StatusTextResponse, UpdateProfileRequest, UserSummary,
};
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
}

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

fn map_auth_error(auth_error: AuthError) -> (StatusCode, Json<ErrorBody>) {
    match auth_error {
        AuthError::Validation { message, .. } => {
            error(StatusCode::BAD_REQUEST, "validation_failed", message)
        }
        AuthError::DuplicateIdentifier => error(
            StatusCode::CONFLICT,
            "duplicate_identifier",
            "an account with this email or username already exists",
        ),
        AuthError::InvalidCredentials => error(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "invalid email or password",
        ),
        AuthError::InvalidSession => error(
            StatusCode::UNAUTHORIZED,
            "invalid_session",
            "invalid or expired session",
        ),
        AuthError::InvalidToken => error(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "invalid access token",
        ),
        AuthError::Password(_) | AuthError::Database(_) => {
            tracing::error!(error = %auth_error, "auth request failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub session_id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = (StatusCode, Json<ErrorBody>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or_else(|| {
                error(
                    StatusCode::UNAUTHORIZED,
                    "invalid_token",
                    "missing bearer token",
                )
            })?;

        let claims = verify_access_token(&state.config, token).map_err(map_auth_error)?;
        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| {
            error(
                StatusCode::UNAUTHORIZED,
                "invalid_token",
                "invalid access token",
            )
        })?;
        let session_id = Uuid::parse_str(&claims.sid).map_err(|_| {
            error(
                StatusCode::UNAUTHORIZED,
                "invalid_token",
                "invalid access token",
            )
        })?;

        let session_active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL AND expires_at > now())",
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "verify session failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;
        if !session_active {
            return Err(error(
                StatusCode::UNAUTHORIZED,
                "invalid_session",
                "invalid or expired session",
            ));
        }

        Ok(Self {
            user_id,
            session_id,
        })
    }
}

async fn auth_response(state: &AppState, pair: TokenPair) -> ApiResult<Json<AuthResponse>> {
    let claims = verify_access_token(&state.config, &pair.access_token).map_err(map_auth_error)?;
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| {
        error(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "invalid access token",
        )
    })?;
    let user = find_user_summary(&state.pool, user_id)
        .await
        .map_err(map_auth_error)?
        .ok_or_else(|| {
            error(
                StatusCode::UNAUTHORIZED,
                "invalid_token",
                "invalid access token",
            )
        })?;

    Ok(Json(AuthResponse {
        access_token: pair.access_token,
        refresh_token: pair.refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: pair.expires_in,
        user,
    }))
}

async fn summary_response(state: &AppState, user_id: Uuid) -> ApiResult<Json<UserSummary>> {
    let user = find_user_summary(&state.pool, user_id)
        .await
        .map_err(map_auth_error)?
        .ok_or_else(|| {
            error(
                StatusCode::UNAUTHORIZED,
                "invalid_token",
                "invalid access token",
            )
        })?;
    Ok(Json(user))
}

pub async fn register(
    State(state): State<AppState>,
    Json(request): Json<RegisterRequest>,
) -> ApiResult<impl IntoResponse> {
    let user = register_user(
        &state.pool,
        NewUser {
            email: request.email,
            username: request.username,
            display_name: request.display_name,
            password: request.password,
        },
    )
    .await
    .map_err(map_auth_error)?;
    let pair = start_session(&state.pool, &state.config, user.id)
        .await
        .map_err(map_auth_error)?;
    let response = auth_response(&state, pair).await?;
    Ok((StatusCode::CREATED, response))
}

pub async fn login(
    State(state): State<AppState>,
    Json(request): Json<LoginRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let pair = sign_in(
        &state.pool,
        &state.config,
        &request.email,
        &request.password,
    )
    .await
    .map_err(map_auth_error)?;
    auth_response(&state, pair).await
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(request): Json<RefreshRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let pair = refresh_session(&state.pool, &state.config, &request.refresh_token)
        .await
        .map_err(map_auth_error)?;
    auth_response(&state, pair).await
}

pub async fn logout(
    State(state): State<AppState>,
    Json(request): Json<LogoutRequest>,
) -> ApiResult<StatusCode> {
    revoke_session(&state.pool, &request.refresh_token)
        .await
        .map_err(map_auth_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_status(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<SetStatusRequest>,
) -> ApiResult<Json<StatusTextResponse>> {
    let status_text =
        super::users::set_status_text(&state.pool, user.user_id, &request.status_text)
            .await
            .map_err(map_auth_error)?;
    if let Ok(server_ids) = super::users::server_ids_for_user(&state.pool, user.user_id).await {
        for server_id in server_ids {
            crate::realtime::publish_event(
                &state,
                crate::realtime::RealtimeEvent::presence_status(
                    &server_id.to_string(),
                    &user.user_id.to_string(),
                    &status_text,
                ),
            )
            .await;
        }
    }
    Ok(Json(StatusTextResponse { status_text }))
}

pub async fn presign_avatar(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<discord_core::servers::PresignAttachmentRequest>,
) -> ApiResult<impl IntoResponse> {
    if request.size_bytes > 2_000_000 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "avatar size_bytes must be at most 2000000",
        ));
    }
    crate::attachments_api::presign_for_context(
        &state,
        user.user_id,
        "avatar",
        user.user_id,
        &request,
    )
    .await
}

pub async fn complete_avatar(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<CompleteAvatarRequest>,
) -> ApiResult<Json<UserSummary>> {
    let file_id = Uuid::parse_str(&request.file_id).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "file_id must be a uuid",
        )
    })?;
    super::users::set_avatar_file(&state.pool, user.user_id, file_id)
        .await
        .map_err(map_auth_error)?;
    summary_response(&state, user.user_id).await
}

pub async fn block_user_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(blocked_id): Path<Uuid>,
) -> ApiResult<Json<UserSummary>> {
    super::users::block_user(&state.pool, user.user_id, blocked_id)
        .await
        .map_err(map_auth_error)?;
    summary_response(&state, blocked_id).await
}

pub async fn unblock_user_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(blocked_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    super::users::unblock_user(&state.pool, user.user_id, blocked_id)
        .await
        .map_err(map_auth_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_blocked_users_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<UserSummary>>> {
    let users = super::users::list_blocked_users(&state.pool, user.user_id)
        .await
        .map_err(map_auth_error)?;
    Ok(Json(users))
}

pub async fn register_device(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<RegisterDeviceRequest>,
) -> ApiResult<impl IntoResponse> {
    let name = request.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "device name must be 1-64 characters",
        ));
    }
    let device = super::devices::create_device(
        &state.pool,
        user.user_id,
        name,
        &request.signing_public_key,
        &request.encryption_public_key,
    )
    .await
    .map_err(|db_error| {
        tracing::error!(error = %db_error, "register device failed");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "internal server error",
        )
    })?;

    sqlx::query("UPDATE sessions SET device_id = $1 WHERE id = $2")
        .bind(device.id)
        .bind(user.session_id)
        .execute(&state.pool)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "link session to device failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    Ok((
        StatusCode::CREATED,
        Json(DeviceSummary {
            id: device.id.to_string(),
            user_id: device.user_id.to_string(),
            name: device.name,
            signing_public_key: device.signing_public_key,
            encryption_public_key: device.encryption_public_key,
            revoked: device.revoked,
        }),
    ))
}

pub async fn set_recovery_vault(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<SetRecoveryVaultRequest>,
) -> ApiResult<StatusCode> {
    if request.ciphertext.trim().is_empty() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "ciphertext must not be empty",
        ));
    }
    super::users::set_recovery_vault(&state.pool, user.user_id, &request.ciphertext)
        .await
        .map_err(map_auth_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_recovery_vault(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<RecoveryVaultResponse>> {
    let ciphertext = super::users::get_recovery_vault(&state.pool, user.user_id)
        .await
        .map_err(map_auth_error)?;
    Ok(Json(RecoveryVaultResponse { ciphertext }))
}

pub async fn list_devices(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<DeviceSummary>>> {
    let devices = super::devices::list_devices(&state.pool, user.user_id)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "list devices failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    Ok(Json(
        devices
            .into_iter()
            .map(|device| DeviceSummary {
                id: device.id.to_string(),
                user_id: device.user_id.to_string(),
                name: device.name,
                signing_public_key: device.signing_public_key,
                encryption_public_key: device.encryption_public_key,
                revoked: device.revoked,
            })
            .collect(),
    ))
}

pub async fn revoke_device(
    State(state): State<AppState>,
    user: AuthUser,
    axum::extract::Path(device_id): axum::extract::Path<Uuid>,
) -> ApiResult<StatusCode> {
    let revoked = super::devices::revoke_device(&state.pool, user.user_id, device_id)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "revoke device failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    if !revoked {
        return Err(error(
            StatusCode::NOT_FOUND,
            "not_found",
            "device not found",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn publish_key_package(
    State(state): State<AppState>,
    user: AuthUser,
    axum::extract::Path(device_id): axum::extract::Path<Uuid>,
    Json(request): Json<PublishKeyPackageRequest>,
) -> ApiResult<impl IntoResponse> {
    let key_package = STANDARD.decode(&request.key_package_b64).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "key_package_b64 must be valid base64",
        )
    })?;
    let hash_ref = STANDARD.decode(&request.hash_ref_b64).map_err(|_| {
        error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "hash_ref_b64 must be valid base64",
        )
    })?;
    if key_package.is_empty() || hash_ref.is_empty() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "key package and hash reference must not be empty",
        ));
    }

    let record = super::devices::store_key_package(
        &state.pool,
        user.user_id,
        device_id,
        &key_package,
        &hash_ref,
    )
    .await
    .map_err(|device_error| match device_error {
        super::devices::DeviceError::NotFound => {
            error(StatusCode::NOT_FOUND, "not_found", "device not found")
        }
        super::devices::DeviceError::Database(db_error) => {
            tracing::error!(error = %db_error, "publish key package failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        }
    })?;

    Ok((
        StatusCode::CREATED,
        Json(KeyPackageResponse {
            id: record.id.to_string(),
            device_id: record.device_id.to_string(),
            key_package_b64: STANDARD.encode(&record.key_package),
            hash_ref_b64: STANDARD.encode(&record.hash_ref),
        }),
    ))
}

pub async fn fetch_next_key_package(
    State(state): State<AppState>,
    _user: AuthUser,
    axum::extract::Path(device_id): axum::extract::Path<Uuid>,
) -> ApiResult<Json<KeyPackageResponse>> {
    let record = super::devices::fetch_next_key_package(&state.pool, device_id)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "fetch key package failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?
        .ok_or_else(|| {
            error(
                StatusCode::NOT_FOUND,
                "not_found",
                "no key package available",
            )
        })?;

    Ok(Json(KeyPackageResponse {
        id: record.id.to_string(),
        device_id: record.device_id.to_string(),
        key_package_b64: STANDARD.encode(&record.key_package),
        hash_ref_b64: STANDARD.encode(&record.hash_ref),
    }))
}

pub async fn search_users_handler(
    State(state): State<AppState>,
    _user: AuthUser,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Json<Vec<UserSummary>>> {
    let query = params.get("q").map(String::as_str).unwrap_or_default();
    let users = super::users::search_users(&state.pool, query)
        .await
        .map_err(map_auth_error)?;
    Ok(Json(users))
}

pub async fn list_user_devices_handler(
    State(state): State<AppState>,
    _user: AuthUser,
    axum::extract::Path(user_id): axum::extract::Path<Uuid>,
) -> ApiResult<Json<Vec<DeviceSummary>>> {
    let devices = super::devices::list_devices(&state.pool, user_id)
        .await
        .map_err(|db_error| {
            tracing::error!(error = %db_error, "list user devices failed");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "internal server error",
            )
        })?;

    Ok(Json(
        devices
            .into_iter()
            .filter(|device| !device.revoked)
            .map(|device| DeviceSummary {
                id: device.id.to_string(),
                user_id: device.user_id.to_string(),
                name: device.name,
                signing_public_key: device.signing_public_key,
                encryption_public_key: device.encryption_public_key,
                revoked: device.revoked,
            })
            .collect(),
    ))
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<UserSummary>> {
    summary_response(&state, user.user_id).await
}

pub async fn update_me(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<UpdateProfileRequest>,
) -> ApiResult<Json<UserSummary>> {
    let updated = update_display_name(&state.pool, user.user_id, &request.display_name)
        .await
        .map_err(map_auth_error)?;
    Ok(Json(updated))
}
