//! Comandos para administrar cuentas desde el servidor, sin pasar por HTTP.

use anyhow::{Result, anyhow, bail};

use super::{service, token};
use crate::platform::{config::Config, error::AppError, state::AppState};

const USAGE: &str = "usage:
  api                         start the server
  api create-account <email>  create an account and show its temporary password
  api reset-password <email>  set a new temporary password and close the account's sessions";

pub async fn run_command(args: &[String]) -> Result<()> {
    let [command, email] = args else {
        bail!(USAGE);
    };
    if !["create-account", "reset-password"].contains(&command.as_str()) {
        bail!(USAGE);
    }
    let state = AppState::connect(Config::from_env()?).await?;
    let result = if command == "create-account" {
        create_account(&state, email).await
    } else {
        replace_password(&state, email).await
    };
    let password = result.map_err(|error| match error {
        AppError::Invalid(errors) => anyhow!(errors.first().unwrap_or_default().to_owned()),
        AppError::Internal(error) => error,
        other => anyhow!("{other:?}"),
    })?;
    println!("Temporary password for {email}: {password}\nChange it after signing in.");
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
