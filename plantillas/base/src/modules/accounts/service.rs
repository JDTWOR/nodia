use std::{net::IpAddr, time::Duration};

use uuid::Uuid;

use super::{
    password,
    repository::{self, Account},
    token,
};
use crate::platform::{
    error::AppError, mail::Mailer, rate_limit, state::AppState, validation::FieldErrors,
};

const QUARTER_HOUR: Duration = Duration::from_secs(15 * 60);
const RESET: &str = "reset";
const RESET_SECONDS: u64 = 30 * 60;

pub(super) async fn login(
    state: &AppState,
    ip: IpAddr,
    email: &str,
    password: String,
) -> Result<Account, AppError> {
    let email = normalize_email(email);
    // Por IP frena a un atacante; por correo, a muchas IP contra una misma cuenta.
    rate_limit::hit(state, &format!("login:ip:{ip}"), 20, QUARTER_HOUR).await?;
    rate_limit::hit(state, &format!("login:email:{email}"), 10, QUARTER_HOUR).await?;

    let account = match repository::by_email(&state.db, &email).await? {
        Some(user) => password::verify(state, password, user.password_hash)
            .await?
            .then_some(user.account),
        None => {
            // Mismo trabajo que con una cuenta real: el tiempo no revela si existe.
            password::hash(state, password).await?;
            None
        }
    };
    account.ok_or(AppError::Unauthorized(
        "El correo o la contraseña no coinciden.",
    ))
}

// nodia:si registro
pub(super) async fn register(
    state: &AppState,
    ip: IpAddr,
    email: &str,
    password: String,
) -> Result<Account, AppError> {
    rate_limit::hit(state, &format!("register:ip:{ip}"), 10, QUARTER_HOUR).await?;
    create(state, email, password).await
}
// nodia:fin

pub(super) async fn create(
    state: &AppState,
    email: &str,
    password: String,
) -> Result<Account, AppError> {
    let email = normalize_email(email);
    let mut errors = FieldErrors::default();
    if !looks_like_email(&email) {
        errors.add("email", "Escribe un correo válido.");
    }
    check_password(&mut errors, "password", &password);
    if !errors.is_empty() {
        return Err(AppError::Invalid(errors));
    }
    let hash = password::hash(state, password).await?;
    repository::create(&state.db, &email, &hash)
        .await?
        .ok_or_else(|| AppError::invalid("email", "Ya existe una cuenta con ese correo."))
}

/// Cierra las demás sesiones: quien llama debe abrir una nueva con la cuenta devuelta.
pub(super) async fn change_password(
    state: &AppState,
    user_id: Uuid,
    current: String,
    new: String,
) -> Result<Account, AppError> {
    rate_limit::hit(state, &format!("password:{user_id}"), 10, QUARTER_HOUR).await?;
    let mut errors = FieldErrors::default();
    check_password(&mut errors, "new_password", &new);
    if !errors.is_empty() {
        return Err(AppError::Invalid(errors));
    }
    let user = repository::by_id(&state.db, user_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !password::verify(state, current, user.password_hash).await? {
        return Err(AppError::invalid(
            "current_password",
            "La contraseña actual no coincide.",
        ));
    }
    let hash = password::hash(state, new).await?;
    repository::set_password(&state.db, user.account, &hash)
        .await?
        .ok_or(AppError::Conflict("La contraseña acaba de cambiar."))
}

/// Responde igual exista o no la cuenta. El envío va aparte para que el tiempo tampoco lo revele.
pub(super) async fn request_reset(
    state: &AppState,
    ip: IpAddr,
    email: &str,
) -> Result<(), AppError> {
    let mailer = state.mailer.clone().ok_or(AppError::NotFound)?;
    let email = normalize_email(email);
    rate_limit::hit(state, &format!("reset:ip:{ip}"), 10, QUARTER_HOUR).await?;
    rate_limit::hit(state, &format!("reset:email:{email}"), 3, QUARTER_HOUR).await?;
    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = send_reset(&state, &mailer, &email).await {
            tracing::error!(error = ?error, "no se pudo enviar el enlace de recuperación");
        }
    });
    Ok(())
}

async fn send_reset(state: &AppState, mailer: &Mailer, email: &str) -> anyhow::Result<()> {
    let Some(user) = repository::by_email(&state.db, email).await? else {
        return Ok(());
    };
    let token = token::create(state, RESET, user.account, RESET_SECONDS).await?;
    let link = mailer.link(&format!("/reset?token={token}"));
    let text = format!(
        "Abre este enlace para elegir una contraseña nueva. Dura 30 minutos y sirve una vez:\n\n\
         {link}\n\n\
         Si no lo pediste, ignora este mensaje: tu contraseña no cambia.\n"
    );
    mailer.send(email, "Recupera tu contraseña", text).await
}

/// El enlace sirve una vez: cambiar la contraseña sube la versión que lleva dentro.
pub(super) async fn reset_password(
    state: &AppState,
    token: &str,
    new: String,
) -> Result<Account, AppError> {
    let expired = || AppError::invalid("token", "El enlace caducó o ya se usó. Pide otro.");
    let mut errors = FieldErrors::default();
    check_password(&mut errors, "password", &new);
    if !errors.is_empty() {
        return Err(AppError::Invalid(errors));
    }
    let account = token::find(state, RESET, token)
        .await?
        .ok_or_else(expired)?;
    let hash = password::hash(state, new).await?;
    repository::set_password(&state.db, account, &hash)
        .await?
        .ok_or_else(expired)
}

/// Para el comando `reset-password`: no pide la contraseña anterior.
pub(super) async fn force_password(
    state: &AppState,
    email: &str,
    new: String,
) -> Result<(), AppError> {
    let missing = || AppError::invalid("email", "No hay ninguna cuenta con ese correo.");
    let user = repository::by_email(&state.db, &normalize_email(email))
        .await?
        .ok_or_else(missing)?;
    let hash = password::hash(state, new).await?;
    repository::set_password(&state.db, user.account, &hash)
        .await?
        .ok_or(AppError::Conflict("La contraseña acaba de cambiar."))?;
    Ok(())
}

fn check_password(errors: &mut FieldErrors, field: &'static str, password: &str) {
    if !(10..=128).contains(&password.chars().count()) {
        errors.add(field, "La contraseña debe tener entre 10 y 128 caracteres.");
    }
}

/// Sin caracteres nulos: PostgreSQL los rechaza y no pueden ser parte de un correo.
fn normalize_email(email: &str) -> String {
    email.trim().replace('\0', "").to_lowercase()
}

/// Comprobación mínima; la única validación real es enviar un correo.
fn looks_like_email(email: &str) -> bool {
    email.chars().count() <= 254
        && !email.contains(char::is_whitespace)
        && email
            .split_once('@')
            .is_some_and(|(user, domain)| !user.is_empty() && domain.contains('.'))
}
