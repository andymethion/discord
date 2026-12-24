use super::sessions::{
    logout as revoke_session, refresh as refresh_session, sign_in, start_session,
    verify_access_token, TokenPair,
};
use super::users::{find_user_summary, register_user, AuthError, NewUser};
use crate::AppState;
use axum::{
    extract::{FromRequestParts, State},
    http::{header, request::Parts, StatusCode},
    response::IntoResponse,
    Json,
};
use discord_core::auth::{
    AuthResponse, LoginRequest, LogoutRequest, RefreshRequest, RegisterRequest, UserSummary,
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

pub async fn me(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<UserSummary>> {
    summary_response(&state, user.user_id).await
}
