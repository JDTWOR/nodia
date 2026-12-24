use askama::Template;
use axum::{
    Form, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use super::{service, session};
use crate::platform::{
    error::AppError,
    security::ClientIp,
    state::AppState,
    web::{self, render},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/login", get(login_page).post(login))
        .route("/register", get(register_page).post(register))
        .route("/logout", post(logout))
}

#[derive(Deserialize)]
struct AuthForm {
    email: String,
    password: String,
}

#[derive(Template, Default)]
#[template(path = "auth.html")]
struct AuthPage<'a> {
    register: bool,
    email: &'a str,
    error: Option<&'a str>,
}

async fn login_page() -> Result<impl IntoResponse, AppError> {
    render(&AuthPage::default())
}

async fn register_page() -> Result<impl IntoResponse, AppError> {
    render(&AuthPage {
        register: true,
        ..Default::default()
    })
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<AuthForm>,
) -> Result<Response, AppError> {
    let user_id = match service::login(&state, ip, &form.email, form.password).await {
        Err(AppError::Unauthorized(message)) => return rejected(false, &form.email, message),
        result => result?,
    };
    let jar = session::start_cookie(&state, jar, user_id).await?;
    Ok((jar, web::redirect(&headers, "/")).into_response())
}

async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<AuthForm>,
) -> Result<Response, AppError> {
    let user_id = match service::register(&state, ip, &form.email, form.password).await {
        Err(AppError::Invalid(errors)) => {
            return rejected(true, &form.email, errors.first().unwrap_or_default());
        }
        result => result?,
    };
    let jar = session::start_cookie(&state, jar, user_id).await?;
    Ok((jar, web::redirect(&headers, "/")).into_response())
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let jar = session::end_cookie(&state, jar).await?;
    Ok((jar, web::redirect(&headers, "/login")).into_response())
}

fn rejected(register: bool, email: &str, message: &str) -> Result<Response, AppError> {
    let page = render(&AuthPage {
        register,
        email,
        error: Some(message),
    })?;
    Ok((StatusCode::UNPROCESSABLE_ENTITY, page).into_response())
}
