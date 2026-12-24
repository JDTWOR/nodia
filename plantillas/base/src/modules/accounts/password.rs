use anyhow::anyhow;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};

use crate::platform::{error::AppError, state::AppState};

pub(super) async fn hash(state: &AppState, password: String) -> Result<String, AppError> {
    run(state, move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|error| anyhow!("argon2: {error}"))
    })
    .await
}

pub(super) async fn verify(
    state: &AppState,
    password: String,
    hash: String,
) -> Result<bool, AppError> {
    run(state, move || {
        let parsed = PasswordHash::new(&hash).map_err(|error| anyhow!("argon2: {error}"))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    })
    .await
}

/// Argon2 tarda decenas de milisegundos: fuera del runtime async y con concurrencia limitada.
async fn run<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<T, AppError> {
    let permit = state.password_slots.clone().acquire_owned().await?;
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await?;
    Ok(result?)
}
