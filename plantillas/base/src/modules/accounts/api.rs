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

use super::{service, session};
use crate::platform::{
    error::{AppError, ErrorBody},
    security::ClientIp,
    state::AppState,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(register))
        .routes(routes!(login))
        .routes(routes!(logout))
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

#[utoipa::path(post, path = "/auth/register", tag = "auth", operation_id = "auth_register",
    responses((status = 201, body = Session), (status = 422, body = ErrorBody)))]
async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(input): Json<Credentials>,
) -> Result<(StatusCode, Json<Session>), AppError> {
    let user_id = service::register(&state, ip, &input.email, input.password).await?;
    let token = session::create(&state, user_id).await?;
    Ok((StatusCode::CREATED, Json(Session { token })))
}

#[utoipa::path(post, path = "/auth/login", tag = "auth", operation_id = "auth_login",
    responses((status = 200, body = Session), (status = 401, body = ErrorBody)))]
async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(input): Json<Credentials>,
) -> Result<Json<Session>, AppError> {
    let user_id = service::login(&state, ip, &input.email, input.password).await?;
    let token = session::create(&state, user_id).await?;
    Ok(Json(Session { token }))
}

#[utoipa::path(post, path = "/auth/logout", tag = "auth", operation_id = "auth_logout",
    security(("bearer" = [])), responses((status = 204)))]
async fn logout(State(state): State<AppState>, request: Request) -> Result<StatusCode, AppError> {
    let (parts, _) = request.into_parts();
    session::end_bearer(&state, &parts).await?;
    Ok(StatusCode::NO_CONTENT)
}
