use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use sqlx::{PgPool, postgres::PgPoolOptions};

// nodia:si cuentas
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use tokio::sync::Semaphore;
// nodia:fin

use super::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    // nodia:si cuentas
    /// Multiplexada y con reconexión: se clona, no necesita pool.
    pub redis: ConnectionManager,
    /// Limita los Argon2 simultáneos: cada uno ocupa ~19 MiB y un núcleo.
    pub password_slots: Arc<Semaphore>,
    // nodia:fin
}

impl AppState {
    pub async fn connect(config: Config) -> Result<Self> {
        let db = PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(5))
            .connect(&config.database_url)
            .await
            .context("no se pudo conectar a PostgreSQL")?;
        Self::with_pool(config, db).await
    }

    /// Los tests entran por aquí con la base que crea `#[sqlx::test]`.
    pub async fn with_pool(config: Config, db: PgPool) -> Result<Self> {
        // nodia:si cuentas
        let client = redis::Client::open(config.redis_url.as_str()).context("REDIS_URL")?;
        let options = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(Duration::from_secs(3)))
            .set_response_timeout(Some(Duration::from_secs(3)));
        let redis = ConnectionManager::new_with_config(client, options)
            .await
            .context("no se pudo conectar a Redis")?;
        // nodia:fin
        Ok(Self {
            db,
            config: Arc::new(config),
            // nodia:si cuentas
            redis,
            password_slots: Arc::new(Semaphore::new(2)),
            // nodia:fin
        })
    }

    // nodia:si cuentas
    pub fn redis_key(&self, suffix: &str) -> String {
        format!("{}:{suffix}", self.config.redis_prefix)
    }
    // nodia:fin
}
