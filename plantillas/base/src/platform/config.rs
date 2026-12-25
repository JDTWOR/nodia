use std::{env, str::FromStr};

use anyhow::{Context, Result, anyhow};

// nodia:si cuentas
#[derive(Clone)]
pub struct MailConfig {
    pub smtp_url: String,
    pub from: String,
    /// Dirección pública de la app, para los enlaces de los correos.
    pub app_url: String,
}
// nodia:fin

/// Toda la configuración se lee y valida al arrancar. Sin `Debug`: contiene credenciales.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    // nodia:si cuentas
    pub redis_url: String,
    /// Prefijo de las claves de Redis; aísla apps y tests que comparten servidor.
    pub redis_prefix: String,
    // nodia:fin
    pub host: String,
    pub port: u16,
    // nodia:si web y cuentas
    pub cookie_secure: bool,
    // nodia:fin
    // nodia:si cuentas
    pub trust_proxy: bool,
    /// Sin `SMTP_URL` no hay recuperación por correo; queda el comando `reset-password`.
    pub mail: Option<MailConfig>,
    // nodia:fin
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            // nodia:si cuentas
            redis_url: required("REDIS_URL")?,
            redis_prefix: or_default("REDIS_PREFIX", "plantilla_app".to_owned())?,
            // nodia:fin
            host: or_default("HOST", "127.0.0.1".to_owned())?,
            port: or_default("PORT", 3000)?,
            // nodia:si web y cuentas
            cookie_secure: or_default("COOKIE_SECURE", true)?,
            // nodia:fin
            // nodia:si cuentas
            trust_proxy: or_default("TRUST_PROXY", false)?,
            mail: match env::var("SMTP_URL") {
                Ok(smtp_url) if !smtp_url.is_empty() => Some(MailConfig {
                    smtp_url,
                    from: required("MAIL_FROM")?,
                    app_url: required("APP_URL")?,
                }),
                _ => None,
            },
            // nodia:fin
        })
    }
}

fn required(name: &str) -> Result<String> {
    env::var(name).with_context(|| format!("falta {name}; copia .env.example a .env"))
}

fn or_default<T: FromStr>(name: &str, default: T) -> Result<T> {
    match env::var(name) {
        Ok(value) => value
            .parse()
            .map_err(|_| anyhow!("{name} tiene un valor no válido")),
        Err(_) => Ok(default),
    }
}
