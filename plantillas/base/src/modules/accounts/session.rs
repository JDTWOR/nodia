//! Sesiones con un token opaco en Redis (ver `token`). A diferencia de un JWT, se revocan:
//! una a una al salir, y todas al cambiar la contraseña.

use axum::{
    extract::FromRequestParts,
    http::request::Parts,
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use super::{repository::Account, token};
use crate::platform::{error::AppError, state::AppState};

// nodia:si web
use crate::platform::web;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};

const COOKIE: &str = "session";
// nodia:fin

// nodia:si api
use axum::http::header;
// nodia:fin

const KIND: &str = "session";
const TTL_SECONDS: u64 = 30 * 24 * 60 * 60;

pub(super) async fn create(state: &AppState, account: Account) -> Result<String, AppError> {
    Ok(token::create(state, KIND, account, TTL_SECONDS).await?)
}

// nodia:si web
pub(super) async fn start_cookie(
    state: &AppState,
    jar: CookieJar,
    account: Account,
) -> Result<CookieJar, AppError> {
    // La sesión previa del navegador se descarta: nunca se reutiliza un token al entrar.
    let jar = end_cookie(state, jar).await?;
    let token = create(state, account).await?;
    Ok(jar.add(cookie(state, token, TTL_SECONDS as i64)))
}

pub(super) async fn end_cookie(state: &AppState, jar: CookieJar) -> Result<CookieJar, AppError> {
    let Some(token) = jar.get(COOKIE).map(|cookie| cookie.value().to_owned()) else {
        return Ok(jar);
    };
    token::revoke(state, KIND, &token).await?;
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
        Some(token) => Ok(token::revoke(state, KIND, &token).await?),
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
        token::find(state, KIND, &token)
            .await
            .map_err(|error| AppError::from(error).into_response())?
            .map(|account| Self { id: account.id })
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
