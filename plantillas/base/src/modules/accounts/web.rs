use askama::Template;
use axum::{
    Form, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use super::{CurrentUser, service, session};
use crate::platform::{
    error::AppError,
    security::ClientIp,
    state::AppState,
    web::{self, render},
};

pub fn router() -> Router<AppState> {
    Router::new()
        // nodia:si registro
        .route("/register", get(register_page).post(register))
        // nodia:fin
        .route("/login", get(login_page).post(login))
        .route("/logout", post(logout))
        .route("/account", get(account_page).post(change_password))
        .route("/forgot", get(forgot_page).post(forgot))
        .route("/reset", get(reset_page).post(reset))
}

#[derive(Deserialize)]
struct AuthForm {
    email: String,
    password: String,
}

#[derive(Template)]
#[template(path = "accounts/login.html")]
struct LoginPage<'a> {
    email: &'a str,
    error: Option<&'a str>,
    can_reset: bool,
}

async fn login_page(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    render(&LoginPage {
        email: "",
        error: None,
        can_reset: state.mailer.is_some(),
    })
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<AuthForm>,
) -> Result<Response, AppError> {
    let account = match service::login(&state, ip, &form.email, form.password).await {
        Err(AppError::Unauthorized(message)) => {
            return rejected(&LoginPage {
                email: &form.email,
                error: Some(message),
                can_reset: state.mailer.is_some(),
            });
        }
        result => result?,
    };
    let jar = session::start_cookie(&state, jar, account).await?;
    Ok((jar, web::redirect(&headers, "/")).into_response())
}

// nodia:si registro
#[derive(Template, Default)]
#[template(path = "accounts/register.html")]
struct RegisterPage<'a> {
    email: &'a str,
    error: Option<&'a str>,
}

async fn register_page() -> Result<impl IntoResponse, AppError> {
    render(&RegisterPage::default())
}

async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<AuthForm>,
) -> Result<Response, AppError> {
    let account = match service::register(&state, ip, &form.email, form.password).await {
        Err(AppError::Invalid(errors)) => {
            return rejected(&RegisterPage {
                email: &form.email,
                error: errors.first(),
            });
        }
        result => result?,
    };
    let jar = session::start_cookie(&state, jar, account).await?;
    Ok((jar, web::redirect(&headers, "/")).into_response())
}
// nodia:fin

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let jar = session::end_cookie(&state, jar).await?;
    Ok((jar, web::redirect(&headers, "/login")).into_response())
}

#[derive(Template)]
#[template(path = "accounts/account.html")]
struct AccountPage<'a> {
    saved: bool,
    error: Option<&'a str>,
}

#[derive(Deserialize)]
struct AccountQuery {
    #[serde(default)]
    saved: bool,
}

#[derive(Deserialize)]
struct PasswordForm {
    current_password: String,
    new_password: String,
}

async fn account_page(
    _user: CurrentUser,
    Query(query): Query<AccountQuery>,
) -> Result<impl IntoResponse, AppError> {
    render(&AccountPage {
        saved: query.saved,
        error: None,
    })
}

async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<PasswordForm>,
) -> Result<Response, AppError> {
    let changed =
        service::change_password(&state, user.id, form.current_password, form.new_password).await;
    let account = match changed {
        Err(AppError::Invalid(errors)) => {
            return rejected(&AccountPage {
                saved: false,
                error: errors.first(),
            });
        }
        result => result?,
    };
    let jar = session::start_cookie(&state, jar, account).await?;
    Ok((jar, web::redirect(&headers, "/account?saved=true")).into_response())
}

#[derive(Template)]
#[template(path = "accounts/forgot.html")]
struct ForgotPage {
    sent: bool,
}

#[derive(Deserialize)]
struct ForgotForm {
    email: String,
}

async fn forgot_page(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    if state.mailer.is_none() {
        return Err(AppError::NotFound);
    }
    render(&ForgotPage { sent: false })
}

async fn forgot(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Form(form): Form<ForgotForm>,
) -> Result<impl IntoResponse, AppError> {
    service::request_reset(&state, ip, &form.email).await?;
    render(&ForgotPage { sent: true })
}

#[derive(Template)]
#[template(path = "accounts/reset.html")]
struct ResetPage<'a> {
    token: &'a str,
    error: Option<&'a str>,
}

#[derive(Deserialize)]
struct ResetQuery {
    token: String,
}

#[derive(Deserialize)]
struct ResetForm {
    token: String,
    password: String,
}

async fn reset_page(Query(query): Query<ResetQuery>) -> Result<impl IntoResponse, AppError> {
    render(&ResetPage {
        token: &query.token,
        error: None,
    })
}

async fn reset(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Form(form): Form<ResetForm>,
) -> Result<Response, AppError> {
    let account = match service::reset_password(&state, &form.token, form.password).await {
        Err(AppError::Invalid(errors)) => {
            return rejected(&ResetPage {
                token: &form.token,
                error: errors.first(),
            });
        }
        result => result?,
    };
    let jar = session::start_cookie(&state, jar, account).await?;
    Ok((jar, web::redirect(&headers, "/")).into_response())
}

fn rejected(page: &impl Template) -> Result<Response, AppError> {
    Ok((StatusCode::UNPROCESSABLE_ENTITY, render(page)?).into_response())
}
