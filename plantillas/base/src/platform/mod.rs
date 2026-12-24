//! Infraestructura compartida. Aquí no va lógica de negocio.

pub mod config;
pub mod error;
pub mod security;
pub mod server;
pub mod state;
pub mod validation;

// nodia:si web
pub mod assets;
pub mod web;
// nodia:fin

// nodia:si cuentas
pub mod mail;
pub mod rate_limit;
// nodia:fin
