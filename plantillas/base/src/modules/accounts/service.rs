use std::{net::IpAddr, time::Duration};

use uuid::Uuid;

use super::{password, repository};
use crate::platform::{error::AppError, rate_limit, state::AppState, validation::FieldErrors};

const QUARTER_HOUR: Duration = Duration::from_secs(15 * 60);

pub(super) async fn login(
    state: &AppState,
    ip: IpAddr,
    email: &str,
    password: String,
) -> Result<Uuid, AppError> {
    let email = normalize_email(email);
    // Por IP frena a un atacante; por correo, a muchas IP contra una misma cuenta.
    rate_limit::hit(state, &format!("login:ip:{ip}"), 20, QUARTER_HOUR).await?;
    rate_limit::hit(state, &format!("login:email:{email}"), 10, QUARTER_HOUR).await?;

    let user_id = match repository::credentials(&state.db, &email).await? {
        Some(user) => password::verify(state, password, user.password_hash)
            .await?
            .then_some(user.id),
        None => {
            // Mismo trabajo que con una cuenta real: el tiempo no revela si existe.
            password::hash(state, password).await?;
            None
        }
    };
    user_id.ok_or(AppError::Unauthorized(
        "El correo o la contraseña no coinciden.",
    ))
}

pub(super) async fn register(
    state: &AppState,
    ip: IpAddr,
    email: &str,
    password: String,
) -> Result<Uuid, AppError> {
    rate_limit::hit(state, &format!("register:ip:{ip}"), 10, QUARTER_HOUR).await?;
    let email = normalize_email(email);
    let mut errors = FieldErrors::default();
    if !looks_like_email(&email) {
        errors.add("email", "Escribe un correo válido.");
    }
    if !(10..=128).contains(&password.chars().count()) {
        errors.add(
            "password",
            "La contraseña debe tener entre 10 y 128 caracteres.",
        );
    }
    if !errors.is_empty() {
        return Err(AppError::Invalid(errors));
    }
    let hash = password::hash(state, password).await?;
    repository::create(&state.db, &email, &hash)
        .await?
        .ok_or_else(|| AppError::invalid("email", "Ya existe una cuenta con ese correo."))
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
