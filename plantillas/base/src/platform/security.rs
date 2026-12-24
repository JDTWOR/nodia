use axum::{
    extract::Request,
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};

// nodia:si web
use axum::{
    http::{HeaderMap, Method},
    response::IntoResponse,
};

use super::error::AppError;
// nodia:fin

// nodia:si cuentas
use super::state::AppState;
use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::request::Parts,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
// nodia:fin

// nodia:si web
const CSP: &str = "default-src 'self'; img-src 'self' data:; object-src 'none'; \
                   base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

// nodia:fin
pub async fn headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        // nodia:si web
        (header::CONTENT_SECURITY_POLICY, CSP),
        // nodia:fin
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "same-origin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    // Respuestas con datos privados: no deben quedar en cachés.
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}

// nodia:si web
/// Protección CSRF junto a la cookie `SameSite=Lax`: toda escritura debe venir del mismo
/// origen. Un webhook externo no manda estas cabeceras de navegador, así que pasa: debe
/// autenticarse por su cuenta (firma).
pub async fn same_origin(request: Request, next: Next) -> Response {
    let safe = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    if safe || comes_from_same_origin(request.headers()) {
        next.run(request).await
    } else {
        AppError::Forbidden.into_response()
    }
}

fn comes_from_same_origin(headers: &HeaderMap) -> bool {
    let text = |name: &str| headers.get(name).map(|value| value.to_str().unwrap_or(""));
    if let Some(site) = text("sec-fetch-site") {
        return matches!(site, "same-origin" | "none");
    }
    match (text("origin"), text("host")) {
        (Some(origin), Some(host)) => origin
            .split_once("://")
            .is_some_and(|(_, authority)| authority.eq_ignore_ascii_case(host)),
        (Some(_), None) => false,
        (None, _) => true,
    }
}

// nodia:fin

// nodia:si cuentas
/// IP del cliente para limitar intentos.
///
/// Usa el ÚLTIMO valor de X-Forwarded-For, el que añade nuestro proxy: los anteriores los
/// escribe el cliente y puede inventarlos.
pub struct ClientIp(pub IpAddr);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let forwarded = parts
            .headers
            .get_all("x-forwarded-for")
            .iter()
            .next_back()
            .and_then(|value| value.to_str().ok()?.rsplit(',').next()?.trim().parse().ok())
            .filter(|_| state.config.trust_proxy);
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(address)| address.ip());
        Ok(Self(
            forwarded
                .or(peer)
                .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
        ))
    }
}

// nodia:fin

// nodia:si web
#[cfg(test)]
mod tests {
    use super::*;

    fn check(pairs: &[(&'static str, &'static str)]) -> bool {
        let headers = pairs
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), HeaderValue::from_static(value)))
            .collect();
        comes_from_same_origin(&headers)
    }

    #[test]
    fn rechaza_otros_origenes() {
        assert!(check(&[("sec-fetch-site", "same-origin")]));
        assert!(!check(&[("sec-fetch-site", "cross-site")]));
        assert!(!check(&[("sec-fetch-site", "same-site")]));
        assert!(check(&[("origin", "https://a.co"), ("host", "a.co")]));
        assert!(!check(&[("origin", "https://b.co"), ("host", "a.co")]));
        assert!(!check(&[("origin", "null"), ("host", "a.co")]));
        assert!(check(&[("host", "a.co")]));
    }
}
// nodia:fin
