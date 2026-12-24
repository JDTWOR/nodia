use std::{io::IsTerminal, net::SocketAddr};

use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;

use super::{config::Config, state::AppState};
use crate::app::build_router;

pub async fn run() -> Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_ansi(std::io::stdout().is_terminal())
        .init();

    let config = Config::from_env()?;
    let address = format!("{}:{}", config.host, config.port);
    let state = AppState::connect(config).await?;

    // SQLx toma un advisory lock: dos instancias arrancando a la vez no chocan.
    sqlx::migrate!()
        .run(&state.db)
        .await
        .context("fallaron las migraciones")?;

    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .with_context(|| format!("no se pudo escuchar en {address}"))?;
    tracing::info!("escuchando en http://{address}");

    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("el servidor HTTP se detuvo")
}

async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate()).expect("registrar SIGTERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
    tracing::info!("apagando");
}
