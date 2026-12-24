//! Un módulo por capacidad del negocio. Cada uno es dueño de sus rutas, SQL y tablas.
//!
//! `nodia recurso` añade líneas junto a los comentarios `nodia:`; no los borres.

use crate::platform::state::AppState;

// nodia:si web
use axum::Router;
// nodia:fin

// nodia:si api
use utoipa_axum::router::OpenApiRouter;
// nodia:fin

// nodia:si cuentas
pub mod accounts;
// nodia:fin
// nodia:modulos

// nodia:si web
pub fn web() -> Router<AppState> {
    Router::new()
        // nodia:si cuentas
        .merge(accounts::web::router())
    // nodia:fin
    // nodia:web
}
// nodia:fin

// nodia:si api
/// Todo cuelga de `/api/v1` y aparece en `/api/openapi.json`.
pub fn api() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        // nodia:si cuentas
        .merge(accounts::api::router())
    // nodia:fin
    // nodia:api
}
// nodia:fin
