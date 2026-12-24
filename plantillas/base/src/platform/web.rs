//! Render de plantillas y convenciones HTMX.

use askama::Template;
use axum::{
    http::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};

use super::error::AppError;

pub fn render(template: &impl Template) -> Result<Html<String>, AppError> {
    Ok(Html(template.render()?))
}

pub fn is_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request")
}

/// Redirección que funciona igual en una navegación normal y en una petición HTMX.
/// (HTMX seguiría un 303 por dentro e incrustaría la página entera en el fragmento.)
pub fn redirect(headers: &HeaderMap, to: &'static str) -> Response {
    if is_htmx(headers) {
        [("hx-redirect", to)].into_response()
    } else {
        Redirect::to(to).into_response()
    }
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorPage<'a> {
    message: &'a str,
}

#[derive(Template)]
#[template(source = r#"<p class="notice">{{ message }}</p>"#, ext = "html")]
struct ErrorFragment<'a> {
    message: &'a str,
}

/// En HTMX el fragmento cae en `#alerts` (ver `htmx-config` en base.html).
pub fn error_html(htmx: bool, message: &str) -> Html<String> {
    let html = if htmx {
        ErrorFragment { message }.render()
    } else {
        ErrorPage { message }.render()
    };
    Html(html.unwrap_or_default())
}
