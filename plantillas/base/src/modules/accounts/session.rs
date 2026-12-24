//! Sesiones opacas en Redis. El cliente guarda un token aleatorio y Redis solo su hash:
//! quien lea Redis no puede suplantar a nadie. A diferencia de un JWT, se revocan.

use axum::{
    extract::FromRequestParts,
    http::request::Parts,
    response::{IntoResponse, Response},
};
use redis::AsyncCommands;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::platform::{error::AppError, state::AppState};

// nodia:si web
use crate::platform::web;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};

const COOKIE: &str = "session";
// nodia:fin

// nodia:si api
use axum::http::header;
// nodia:fin

const TTL_SECONDS: u64 = 30 * 24 * 60 * 60;

pub(super) async fn create(state: &AppState, user_id: Uuid) -> Result<String, AppError> {
    // Dos UUIDv4: 244 bits del generador del sistema operativo.
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let _: () = state
        .redis
        .clone()
        .set_ex(key(state, &token), user_id.to_string(), TTL_SECONDS)
        .await?;
    Ok(token)
}

async fn revoke(state: &AppState, token: &str) -> Result<(), AppError> {
    let _: () = state.redis.clone().del(key(state, token)).await?;
    Ok(())
}

fn key(state: &AppState, token: &str) -> String {
    let hash: String = Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    state.redis_key(&format!("session:{hash}"))
}

// nodia:si web
pub(super) async fn start_cookie(
    state: &AppState,
    jar: CookieJar,
    user_id: Uuid,
) -> Result<CookieJar, AppError> {
    // La sesión previa del navegador se descarta: nunca se reutiliza un token al entrar.
    let jar = end_cookie(state, jar).await?;
    let token = create(state, user_id).await?;
    Ok(jar.add(cookie(state, token, TTL_SECONDS as i64)))
}

pub(super) async fn end_cookie(state: &AppState, jar: CookieJar) -> Result<CookieJar, AppError> {
    let Some(token) = jar.get(COOKIE).map(|cookie| cookie.value().to_owned()) else {
        return Ok(jar);
    };
    revoke(state, &token).await?;
    Ok(jar.add(cookie(state, String::new(), 0)))
}

fn cookie(state: &AppState, value: String, seconds: i64) -> Cookie<'static> {
    Cookie::build((COOKIE, value))
        .path("/")
        .http_only(true)
        .secure(state.config.cookie_secure)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::seconds(seconds))
        .build()
}
// nodia:fin

// nodia:si api
pub(super) async fn end_bearer(state: &AppState, parts: &Parts) -> Result<(), AppError> {
    match bearer(parts) {
        Some(token) => revoke(state, &token).await,
        None => Ok(()),
    }
}

fn bearer(parts: &Parts) -> Option<String> {
    let value = parts.headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    value.strip_prefix("Bearer ").map(str::to_owned)
}
// nodia:fin

/// Ponerlo como argumento de un handler exige sesión.
/// Autentica, no autoriza: cada consulta debe filtrar además por `user.id`.
#[derive(Clone, Copy)]
pub struct CurrentUser {
    pub id: Uuid,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // nodia:si api
        let token = bearer(parts);
        // nodia:fin
        // nodia:si web y api
        let token = token.or_else(|| cookie_token(parts));
        // nodia:fin
        // nodia:si no api
        //~ let token = cookie_token(parts);
        // nodia:fin
        let Some(token) = token else {
            return Err(anonymous(parts));
        };
        let user_id: Option<String> = state
            .redis
            .clone()
            .get(key(state, &token))
            .await
            .map_err(|error| AppError::from(error).into_response())?;
        user_id
            .and_then(|value| value.parse().ok())
            .map(|id| Self { id })
            .ok_or_else(|| anonymous(parts))
    }
}

// nodia:si web
fn cookie_token(parts: &Parts) -> Option<String> {
    CookieJar::from_headers(&parts.headers)
        .get(COOKIE)
        .map(|cookie| cookie.value().to_owned())
}
// nodia:fin

// nodia:si web y api
fn anonymous(parts: &Parts) -> Response {
    // `OriginalUri`: dentro de un `nest`, la URI normal ya no lleva el prefijo.
    let path = parts
        .extensions
        .get::<axum::extract::OriginalUri>()
        .map_or(parts.uri.path(), |uri| uri.path());
    if path.starts_with("/api/") {
        AppError::Unauthorized("Hace falta iniciar sesión.").into_response()
    } else {
        web::redirect(&parts.headers, "/login")
    }
}
// nodia:fin
// nodia:si no api
//~ fn anonymous(parts: &Parts) -> Response {
//~ web::redirect(&parts.headers, "/login")
//~ }
// nodia:fin
// nodia:si no web
//~ fn anonymous(_parts: &Parts) -> Response {
//~ AppError::Unauthorized("Hace falta iniciar sesión.").into_response()
//~ }
// nodia:fin
