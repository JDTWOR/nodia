use axum::{
    Json,
    extract::{Request, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::{
    Modify, ToSchema,
    openapi::{
        OpenApi,
        security::{Http, HttpAuthScheme, SecurityScheme},
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{CurrentUser, service, session};
use crate::platform::{
    error::{AppError, ErrorBody},
    security::ClientIp,
    state::AppState,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        // nodia:si registro
        .routes(routes!(register))
        // nodia:fin
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(change_password))
        .routes(routes!(forgot))
        .routes(routes!(reset))
}

/// Declara `Authorization: Bearer <token>` en el documento OpenAPI.
pub struct BearerScheme;

impl Modify for BearerScheme {
    fn modify(&self, openapi: &mut OpenApi) {
        openapi
            .components
            .get_or_insert_default()
            .add_security_scheme(
                "bearer",
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
    }
}

#[derive(Deserialize, ToSchema)]
struct Credentials {
    email: String,
    /// Entre 10 y 128 caracteres.
    password: String,
}

#[derive(Serialize, ToSchema)]
struct Session {
    /// Se envía como `Authorization: Bearer <token>`. Dura 30 días.
    token: String,
}

// nodia:si registro
#[utoipa::path(post, path = "/auth/register", tag = "auth", operation_id = "auth_register",
    responses((status = 201, body = Session), (status = 422, body = ErrorBody)))]
async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(input): Json<Credentials>,
) -> Result<(StatusCode, Json<Session>), AppError> {
    let account = service::register(&state, ip, &input.email, input.password).await?;
    let token = session::create(&state, account).await?;
    Ok((StatusCode::CREATED, Json(Session { token })))
}
// nodia:fin

#[utoipa::path(post, path = "/auth/login", tag = "auth", operation_id = "auth_login",
    responses((status = 200, body = Session), (status = 401, body = ErrorBody)))]
async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(input): Json<Credentials>,
) -> Result<Json<Session>, AppError> {
    let account = service::login(&state, ip, &input.email, input.password).await?;
    let token = session::create(&state, account).await?;
    Ok(Json(Session { token }))
}

#[utoipa::path(post, path = "/auth/logout", tag = "auth", operation_id = "auth_logout",
    security(("bearer" = [])), responses((status = 204)))]
async fn logout(State(state): State<AppState>, request: Request) -> Result<StatusCode, AppError> {
    let (parts, _) = request.into_parts();
    session::end_bearer(&state, &parts).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
struct PasswordChange {
    current_password: String,
    /// Entre 10 y 128 caracteres.
    new_password: String,
}

/// Cierra todas las sesiones, incluida la actual, y devuelve una nueva.
#[utoipa::path(post, path = "/auth/password", tag = "auth", operation_id = "auth_password",
    security(("bearer" = [])),
    responses((status = 200, body = Session), (status = 401, body = ErrorBody),
        (status = 422, body = ErrorBody)))]
async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(input): Json<PasswordChange>,
) -> Result<Json<Session>, AppError> {
    let account =
        service::change_password(&state, user.id, input.current_password, input.new_password)
            .await?;
    let token = session::create(&state, account).await?;
    Ok(Json(Session { token }))
}

#[derive(Deserialize, ToSchema)]
struct Forgot {
    email: String,
}

/// Envía un enlace a `APP_URL/reset?token=…`. Responde igual si la cuenta no existe.
#[utoipa::path(post, path = "/auth/forgot", tag = "auth", operation_id = "auth_forgot",
    responses((status = 202), (status = 404, body = ErrorBody, description = "Sin SMTP_URL")))]
async fn forgot(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(input): Json<Forgot>,
) -> Result<StatusCode, AppError> {
    service::request_reset(&state, ip, &input.email).await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize, ToSchema)]
struct Reset {
    /// El que llegó en el enlace del correo.
    token: String,
    /// Entre 10 y 128 caracteres.
    password: String,
}

#[utoipa::path(post, path = "/auth/reset", tag = "auth", operation_id = "auth_reset",
    responses((status = 200, body = Session), (status = 422, body = ErrorBody)))]
async fn reset(
    State(state): State<AppState>,
    Json(input): Json<Reset>,
) -> Result<Json<Session>, AppError> {
    let account = service::reset_password(&state, &input.token, input.password).await?;
    let token = session::create(&state, account).await?;
    Ok(Json(Session { token }))
}
