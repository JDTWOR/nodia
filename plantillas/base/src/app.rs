//! Composición: une los routers de cada módulo y aplica las capas comunes.

use std::time::Duration;

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderName, StatusCode},
    middleware,
    routing::get,
};
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer,
    compression::CompressionLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::{DefaultOnResponse, TraceLayer},
};

use crate::{
    modules,
    platform::{
        error::{AppError, render_errors},
        security,
        state::AppState,
    },
};

// nodia:si api
use axum::Json;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
// nodia:fin

// nodia:si web
use crate::platform::{assets, web::render};
use askama::Template;
use axum::response::IntoResponse;
// nodia:fin

// nodia:si web y cuentas
use crate::modules::accounts::CurrentUser;
// nodia:fin

// nodia:si api y cuentas
use crate::modules::accounts::BearerScheme;
// nodia:fin

static REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

// nodia:si api
#[derive(OpenApi)]
#[openapi(
    info(title = "Plantilla App"),
    // nodia:si cuentas
    modifiers(&BearerScheme),
    // nodia:fin
)]
struct ApiDoc;
// nodia:fin

pub fn build_router(state: AppState) -> Router {
    // La primera capa de la lista es la más externa.
    let layers = ServiceBuilder::new()
        .layer(SetRequestIdLayer::new(REQUEST_ID.clone(), MakeRequestUuid))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(request_span)
                .on_response(DefaultOnResponse::new().level(tracing::Level::INFO)),
        )
        .layer(PropagateRequestIdLayer::new(REQUEST_ID.clone()))
        .layer(middleware::from_fn(security::headers))
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(render_errors))
        .layer(CatchPanicLayer::new())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(15),
        ))
        .layer(DefaultBodyLimit::max(64 * 1024));

    // nodia:si web
    let layers = layers.layer(middleware::from_fn(security::same_origin));
    // nodia:fin

    let router = Router::new();

    // nodia:si web
    let router = router
        .route("/", get(home))
        .merge(assets::router())
        .merge(modules::web());
    // nodia:fin

    // nodia:si api
    let (api, openapi) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api/v1", modules::api())
        .split_for_parts();
    let router = router
        .merge(api)
        .route("/api/openapi.json", get(|| async { Json(openapi) }));
    // nodia:fin

    router
        .fallback(|| async { AppError::NotFound })
        .layer(layers)
        // Fuera de las capas: las sondas no llenan los logs.
        .route("/health/live", get(|| async { StatusCode::NO_CONTENT }))
        .route("/health/ready", get(ready))
        .with_state(state)
}

// nodia:si web
#[derive(Template)]
#[template(path = "home.html")]
struct HomePage;

async fn home(
    // nodia:si cuentas
    _user: CurrentUser,
    // nodia:fin
) -> Result<impl IntoResponse, AppError> {
    render(&HomePage)
}
// nodia:fin

async fn ready(State(state): State<AppState>) -> StatusCode {
    match tokio::time::timeout(Duration::from_secs(3), check(&state)).await {
        Ok(Ok(())) => StatusCode::NO_CONTENT,
        Ok(Err(error)) => {
            tracing::error!(error = ?error, "readiness failed");
            StatusCode::SERVICE_UNAVAILABLE
        }
        Err(_) => {
            tracing::error!("readiness timed out");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

async fn check(state: &AppState) -> anyhow::Result<()> {
    sqlx::query("SELECT 1").execute(&state.db).await?;
    // nodia:si cuentas
    redis::cmd("PING")
        .query_async::<()>(&mut state.redis.clone())
        .await?;
    // nodia:fin
    Ok(())
}

fn request_span(request: &Request) -> tracing::Span {
    let id = request
        .headers()
        .get(&REQUEST_ID)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    // Solo la ruta: la query puede llevar datos personales.
    tracing::info_span!("http", id, method = %request.method(), path = request.uri().path())
}
