//! Registro, inicio de sesión y `CurrentUser`, el extractor que protege rutas.

mod password;
mod repository;
mod service;
mod session;

// nodia:si web
pub(super) mod web;
// nodia:fin

// nodia:si api
pub(super) mod api;

pub use api::BearerScheme;
// nodia:fin

pub use session::CurrentUser;
