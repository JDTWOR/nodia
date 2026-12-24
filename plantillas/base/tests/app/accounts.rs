use axum::http::StatusCode;
use sqlx::PgPool;

// nodia:si web
use axum::http::header;
// nodia:fin

use crate::{client::Client, smtp::Inbox};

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
    let good = format!("email= ANA@example.com&password={}", client.password);
    let reply = client.form("POST", "/login", &good).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
    for attribute in ["HttpOnly", "Secure", "SameSite=Lax"] {
        assert!(cookie.contains(attribute), "{cookie}");
    }
    let reply = client.form("POST", "/register", &good).await;
    // nodia:si registro
    assert!(reply.body.contains("Ya existe una cuenta"));
    // nodia:fin
    // nodia:si no registro
    //~ assert_eq!(reply.status, StatusCode::NOT_FOUND);
    // nodia:fin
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

    let repeated = serde_json::json!({ "email": "Ana@Example.com", "password": client.password });
    let reply = client
        .json("POST", "/api/v1/auth/register", &repeated)
        .await;
    // nodia:si registro
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(reply.json()["error"]["fields"]["email"].is_string());
    // nodia:fin
    // nodia:si no registro
    //~ assert_eq!(reply.status, StatusCode::NOT_FOUND);
    // nodia:fin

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

// nodia:si web
#[sqlx::test]
async fn cambia_la_clave_web(db: PgPool) {
    let mut client = Client::new(&db).await;
    client.register("ana@example.com").await;
    client.token = None;
    let mut old = client.other();
    old.cookie = client.cookie.clone();

    let bad = "current_password=equivocada&new_password=otra clave larga";
    let reply = client.form("POST", "/account", bad).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    let good = format!(
        "current_password={}&new_password=otra clave larga",
        client.password
    );
    let reply = client.form("POST", "/account", &good).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);

    // Esta sesión sigue; las demás se cierran.
    assert_eq!(client.get("/").await.status, StatusCode::OK);
    assert_eq!(old.get("/").await.status, StatusCode::SEE_OTHER);
    // Y las de una cuenta a la que se le repone la clave desde el servidor, también.
    client.replace_password("ana@example.com").await;
    assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);
}

#[sqlx::test]
async fn recupera_la_clave_web(db: PgPool) {
    let mut inbox = Inbox::start().await;
    let mut client = Client::with_mail(&db, &inbox.url).await;
    client.register("ana@example.com").await;
    let mut visitor = client.other();

    let unknown = visitor
        .form("POST", "/forgot", "email=nadie@example.com")
        .await;
    let known = visitor
        .form("POST", "/forgot", "email=Ana@example.com")
        .await;
    assert_eq!((unknown.status, &unknown.body), (known.status, &known.body));

    // El primer correo que llega es el de Ana: al desconocido no se le escribe.
    let mail = inbox.next().await;
    assert!(mail.contains("To: ana@example.com"), "{mail}");
    let token = Inbox::token(&mail);
    let page = visitor.get(&format!("/reset?token={token}")).await;
    assert!(page.body.contains(&token));

    let short = format!("token={token}&password=corta");
    let reply = visitor.form("POST", "/reset", &short).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    let form = format!("token={token}&password=clave recuperada");
    let reply = visitor.form("POST", "/reset", &form).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
    assert_eq!(visitor.get("/").await.status, StatusCode::OK);

    let reply = visitor.form("POST", "/reset", &form).await;
    assert!(reply.body.contains("ya se usó"), "{}", reply.body);
    client.token = None;
    assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);
}

#[sqlx::test]
async fn sin_correo_no_ofrece_recuperar(db: PgPool) {
    let mut client = Client::new(&db).await;
    assert!(!client.get("/login").await.body.contains("/forgot"));
    assert_eq!(client.get("/forgot").await.status, StatusCode::NOT_FOUND);
}
// nodia:fin

// nodia:si api
#[sqlx::test]
async fn claves_api(db: PgPool) {
    let mut inbox = Inbox::start().await;
    let mut client = Client::with_mail(&db, &inbox.url).await;
    client.register("ana@example.com").await;
    // Que responda por el token y no por la cookie.
    client.cookie = None;
    let change = serde_json::json!({
        "current_password": client.password, "new_password": "otra clave larga",
    });
    let reply = client.json("POST", "/api/v1/auth/password", &change).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let reply2 = client.json("POST", "/api/v1/auth/password", &change).await;
    assert_eq!(reply2.status, StatusCode::UNAUTHORIZED);
    client.token = Some(reply.json()["token"].as_str().unwrap().to_owned());
    let reply = client.json("POST", "/api/v1/auth/password", &change).await;
    assert!(reply.json()["error"]["fields"]["current_password"].is_string());

    let forgot = serde_json::json!({ "email": "ana@example.com" });
    let reply = client.json("POST", "/api/v1/auth/forgot", &forgot).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);
    let token = Inbox::token(&inbox.next().await);
    let reset = serde_json::json!({ "token": token, "password": "clave recuperada" });
    let reply = client.json("POST", "/api/v1/auth/reset", &reset).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let reply = client.json("POST", "/api/v1/auth/reset", &reset).await;
    assert!(reply.json()["error"]["fields"]["token"].is_string());
}
// nodia:fin
