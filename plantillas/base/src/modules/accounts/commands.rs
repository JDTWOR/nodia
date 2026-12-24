//! Comandos para administrar cuentas desde el servidor, sin pasar por HTTP.

use anyhow::{Result, anyhow, bail};

use super::{service, token};
use crate::platform::{config::Config, error::AppError, state::AppState};

const USAGE: &str = "uso:
  api                        arranca el servidor
  api crear-cuenta <correo>  crea una cuenta y muestra su contraseña temporal
  api nueva-clave <correo>   cambia la contraseña y cierra las sesiones de la cuenta";

pub async fn run_command(args: &[String]) -> Result<()> {
    let [command, email] = args else {
        bail!(USAGE);
    };
    if !["crear-cuenta", "nueva-clave"].contains(&command.as_str()) {
        bail!(USAGE);
    }
    let state = AppState::connect(Config::from_env()?).await?;
    let result = if command == "crear-cuenta" {
        create_account(&state, email).await
    } else {
        replace_password(&state, email).await
    };
    let password = result.map_err(|error| match error {
        AppError::Invalid(errors) => anyhow!(errors.first().unwrap_or_default().to_owned()),
        AppError::Internal(error) => error,
        other => anyhow!("{other:?}"),
    })?;
    println!("Contraseña temporal para {email}: {password}\nCámbiala al entrar.");
    Ok(())
}

/// Devuelve la contraseña generada: no se guarda en ningún otro sitio.
pub async fn create_account(state: &AppState, email: &str) -> Result<String, AppError> {
    let password = temporary_password();
    service::create(state, email, password.clone()).await?;
    Ok(password)
}

pub async fn replace_password(state: &AppState, email: &str) -> Result<String, AppError> {
    let password = temporary_password();
    service::force_password(state, email, password.clone()).await?;
    Ok(password)
}

fn temporary_password() -> String {
    token::generate()[..20].to_owned()
}
