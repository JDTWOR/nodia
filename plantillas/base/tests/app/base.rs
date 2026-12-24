use axum::http::StatusCode;
use sqlx::PgPool;

use crate::client::Client;

#[sqlx::test]
async fn salud_y_cabeceras(db: PgPool) {
    let mut client = Client::new(&db).await;
    let reply = client.get("/health/ready").await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let reply = client.get("/no-existe").await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert!(reply.headers.contains_key("x-request-id"));
    assert_eq!(reply.headers["x-content-type-options"], "nosniff");
}

// nodia:si web
#[sqlx::test]
async fn errores_html(db: PgPool) {
    let mut client = Client::new(&db).await;
    let page = client.get("/no-existe").await;
    assert!(page.body.contains("<html"));
    assert!(page.headers.contains_key("content-security-policy"));

    let fragment = client
        .send(
            "GET",
            "/no-existe",
            "text/plain",
            String::new(),
            &[("hx-request", "true")],
        )
        .await;
    assert!(fragment.body.contains("notice") && !fragment.body.contains("<html"));

    let origin = [("origin", "https://malo.test")];
    let reply = client
        .send("POST", "/no-existe", "text/plain", String::new(), &origin)
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}
// nodia:fin

// nodia:si api
#[sqlx::test]
async fn errores_json_y_openapi(db: PgPool) {
    let mut client = Client::new(&db).await;
    let reply = client.get("/api/v1/no-existe").await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.json()["error"]["code"], "not_found");
    let reply = client.get("/api/openapi.json").await;
    assert_eq!(reply.json()["info"]["title"], "Plantilla App");
}
// nodia:fin
