use axum::http::StatusCode;
use sqlx::PgPool;

// nodia:si web
use axum::http::header;
// nodia:fin

use crate::client::{Client, PASSWORD};

// nodia:si web
#[sqlx::test]
async fn sesion_web(db: PgPool) {
    let mut client = Client::new(&db).await;
    let reply = client.get("/").await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    assert_eq!(reply.headers[header::LOCATION], "/login");

    client.register("ana@example.com").await;
    client.token = None;
    assert_eq!(client.get("/").await.status, StatusCode::OK);

    // Salir revoca en el servidor: el token copiado deja de valer.
    let stolen = client.cookie.clone();
    client.form("POST", "/logout", "").await;
    client.cookie = stolen;
    assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);

    let bad = "email=ana@example.com&password=equivocada";
    let reply = client.form("POST", "/login", bad).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    let good = format!("email= ANA@example.com&password={PASSWORD}");
    let reply = client.form("POST", "/login", &good).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
    for attribute in ["HttpOnly", "Secure", "SameSite=Lax"] {
        assert!(cookie.contains(attribute), "{cookie}");
    }
    let reply = client.form("POST", "/register", &good).await;
    assert!(reply.body.contains("Ya existe una cuenta"));
}
// nodia:fin

// nodia:si api
#[sqlx::test]
async fn sesion_api(db: PgPool) {
    let mut client = Client::new(&db).await;
    client.register("ana@example.com").await;
    let reply = client
        .json("POST", "/api/v1/auth/logout", &serde_json::Value::Null)
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);

    let repeated = serde_json::json!({ "email": "Ana@Example.com", "password": PASSWORD });
    let reply = client
        .json("POST", "/api/v1/auth/register", &repeated)
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(reply.json()["error"]["fields"]["email"].is_string());

    let bad = serde_json::json!({ "email": "ana@example.com", "password": "no" });
    let reply = client.json("POST", "/api/v1/auth/login", &bad).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    let missing = serde_json::json!({ "email": "ana@example.com" });
    let reply = client.json("POST", "/api/v1/auth/login", &missing).await;
    assert!(reply.body.contains("password"), "{}", reply.body);
}
// nodia:fin

#[sqlx::test]
async fn limita_intentos(db: PgPool) {
    let mut client = Client::new(&db).await;
    let mut last = StatusCode::OK;
    for _ in 0..11 {
        // nodia:si web
        let form = "email=x@example.com&password=no";
        last = client.form("POST", "/login", form).await.status;
        // nodia:fin
        // nodia:si no web
        //~ let body = serde_json::json!({ "email": "x@example.com", "password": "no" });
        //~ last = client.json("POST", "/api/v1/auth/login", &body).await.status;
        // nodia:fin
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}
