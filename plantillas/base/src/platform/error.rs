use axum::{
    extract::Request,
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

// nodia:si api
use axum::{Json, body::to_bytes};
use serde::Serialize;
use std::collections::BTreeMap;
// nodia:fin

use super::validation::FieldErrors;

// nodia:si web
use super::web;
// nodia:fin

/// Error común de los handlers. `render_errors` le da cuerpo HTML o JSON.
///
/// No implementa `std::error::Error` a propósito: chocaría con el `From` genérico
/// que permite usar `?` con cualquier error interno.
#[derive(Debug)]
pub enum AppError {
    NotFound,
    Forbidden,
    TooManyRequests,
    Unauthorized(&'static str),
    Conflict(&'static str),
    /// Datos no válidos, con un mensaje por campo.
    Invalid(FieldErrors),
    /// La causa va al log; al usuario solo le llega un mensaje genérico.
    Internal(anyhow::Error),
}

impl AppError {
    pub fn invalid(field: &'static str, message: &'static str) -> Self {
        let mut errors = FieldErrors::default();
        errors.add(field, message);
        Self::Invalid(errors)
    }

    /// Para un `DELETE`: si otra tabla aún apunta a la fila, es un conflicto y no un fallo.
    pub fn from_delete(error: sqlx::Error) -> Self {
        if error
            .as_database_error()
            .is_some_and(|error| error.is_foreign_key_violation())
        {
            Self::Conflict("No se puede eliminar: hay otros registros que lo usan.")
        } else {
            error.into()
        }
    }
}

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(error: E) -> Self {
        Self::Internal(error.into())
    }
}

/// Viaja en las extensiones de la respuesta hasta `render_errors`.
#[derive(Clone, Default)]
struct ErrorInfo {
    message: Option<String>,
    // nodia:si api
    fields: FieldErrors,
    // nodia:fin
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let mut info = ErrorInfo::default();
        let status = match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            Self::Unauthorized(message) => {
                info.message = Some(message.to_owned());
                StatusCode::UNAUTHORIZED
            }
            Self::Conflict(message) => {
                info.message = Some(message.to_owned());
                StatusCode::CONFLICT
            }
            Self::Invalid(errors) => {
                info.message = errors.first().map(str::to_owned);
                // nodia:si api
                info.fields = errors;
                // nodia:fin
                StatusCode::UNPROCESSABLE_ENTITY
            }
            Self::Internal(cause) => {
                tracing::error!(error = ?cause, "error interno");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let mut response = status.into_response();
        response.extensions_mut().insert(info);
        response
    }
}

// nodia:si api
/// Forma de todos los errores de la API.
#[derive(Serialize, utoipa::ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct ErrorDetail {
    /// Estable: es lo que debe mirar un cliente.
    pub code: &'static str,
    pub message: String,
    /// Mensaje por campo cuando `code` es `invalid`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<&'static str, String>,
}

fn code(status: StatusCode) -> &'static str {
    match status {
        StatusCode::UNAUTHORIZED => "unauthorized",
        StatusCode::FORBIDDEN => "forbidden",
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::CONFLICT => "conflict",
        StatusCode::UNPROCESSABLE_ENTITY => "invalid",
        StatusCode::TOO_MANY_REQUESTS => "too_many_requests",
        _ if status.is_client_error() => "bad_request",
        _ => "internal",
    }
}
// nodia:fin

/// Da cuerpo a cualquier error que no lo tenga: los de `AppError`, los rechazos de
/// extractores, el timeout y los panics.
pub async fn render_errors(request: Request, next: Next) -> Response {
    // nodia:si web y api
    let is_api = request.uri().path().starts_with("/api/");
    // nodia:fin
    // nodia:si web
    let is_htmx = web::is_htmx(request.headers());
    // nodia:fin
    let response = next.run(request).await;
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let ready = content_type.starts_with("text/html") || content_type.contains("json");
    if !(status.is_client_error() || status.is_server_error()) || ready {
        return response;
    }

    // nodia:si api
    let (mut parts, body) = response.into_parts();
    // nodia:fin
    // nodia:si no api
    //~ let (mut parts, _) = response.into_parts();
    // nodia:fin
    let info = parts.extensions.remove::<ErrorInfo>().unwrap_or_default();
    let message = match info.message {
        Some(message) => message,
        // nodia:si api
        // Los rechazos de Axum dicen qué falta en el JSON o en la URL: a quien integra le sirve.
        // nodia:fin
        // nodia:si web y api
        None if !is_api => public_message(status).to_owned(),
        // nodia:fin
        // nodia:si api
        None if status.is_client_error() => {
            let detail = to_bytes(body, 4096).await.unwrap_or_default();
            match String::from_utf8_lossy(&detail) {
                detail if detail.is_empty() => public_message(status).to_owned(),
                detail => detail.into_owned(),
            }
        }
        // nodia:fin
        None => public_message(status).to_owned(),
    };
    parts.headers.remove(header::CONTENT_TYPE);
    parts.headers.remove(header::CONTENT_LENGTH);

    // nodia:si web y api
    if !is_api {
        return (status, parts.headers, web::error_html(is_htmx, &message)).into_response();
    }
    // nodia:fin
    // nodia:si api
    let error = ErrorDetail {
        code: code(status),
        message,
        fields: info.fields.into_inner(),
    };
    (status, parts.headers, Json(ErrorBody { error })).into_response()
    // nodia:fin
    // nodia:si no api
    //~ (status, parts.headers, web::error_html(is_htmx, &message)).into_response()
    // nodia:fin
}

fn public_message(status: StatusCode) -> &'static str {
    match status {
        StatusCode::NOT_FOUND => "No encontramos lo que buscas.",
        StatusCode::FORBIDDEN => "No tienes permiso para hacer esto.",
        StatusCode::PAYLOAD_TOO_LARGE => "El contenido enviado es demasiado grande.",
        StatusCode::TOO_MANY_REQUESTS => "Demasiados intentos. Espera unos minutos.",
        _ if status.is_client_error() => "La petición no es válida.",
        _ => "Algo falló de nuestro lado. Inténtalo de nuevo.",
    }
}
