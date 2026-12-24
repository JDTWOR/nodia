#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use plantilla_app::{
    app::build_router,
    platform::{config::Config, state::AppState},
};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

pub const PASSWORD: &str = "una clave larga";

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("no es JSON: {}", self.body))
    }
}

pub struct Client {
    pub db: PgPool,
    app: Router,
    pub cookie: Option<String>,
    pub token: Option<String>,
}

impl Client {
    pub async fn new(db: &PgPool) -> Self {
        let config = Config {
            database_url: String::new(),
            // nodia:si cuentas
            redis_url: std::env::var("REDIS_URL").expect("REDIS_URL es obligatoria"),
            redis_prefix: format!("test:{}", uuid::Uuid::new_v4()),
            // nodia:fin
            host: String::new(),
            port: 0,
            // nodia:si web y cuentas
            cookie_secure: true,
            // nodia:fin
            // nodia:si cuentas
            trust_proxy: false,
            // nodia:fin
        };
        let state = AppState::with_pool(config, db.clone()).await.unwrap();
        Self {
            db: db.clone(),
            app: build_router(state),
            cookie: None,
            token: None,
        }
    }

    /// Otro cliente, sin sesión, contra la misma app.
    pub fn other(&self) -> Self {
        Self {
            db: self.db.clone(),
            app: self.app.clone(),
            cookie: None,
            token: None,
        }
    }

    pub async fn send(
        &mut self,
        method: &str,
        uri: &str,
        content_type: &str,
        body: String,
        extra: &[(&str, &str)],
    ) -> Reply {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "app.test")
            .header(header::CONTENT_TYPE, content_type);
        if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        if let Some(token) = &self.token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        for (name, value) in extra {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::from(body)).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        if let Some(cookie) = parts.headers.get(header::SET_COOKIE) {
            let cookie = cookie.to_str().unwrap();
            self.cookie = Some(cookie.split(';').next().unwrap().to_owned());
        }
        let bytes = body.collect().await.unwrap().to_bytes();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8(bytes.to_vec()).unwrap(),
        }
    }

    pub async fn get(&mut self, uri: &str) -> Reply {
        self.form("GET", uri, "").await
    }

    pub async fn form(&mut self, method: &str, uri: &str, form: &str) -> Reply {
        let kind = "application/x-www-form-urlencoded";
        self.send(method, uri, kind, form.to_owned(), &[]).await
    }

    pub async fn json(&mut self, method: &str, uri: &str, body: &Value) -> Reply {
        self.send(method, uri, "application/json", body.to_string(), &[])
            .await
    }

    // nodia:si cuentas
    /// Crea una cuenta y deja la sesión iniciada en todas las interfaces.
    pub async fn register(&mut self, email: &str) {
        // nodia:si web
        let form = format!("email={email}&password={PASSWORD}");
        let reply = self.form("POST", "/register", &form).await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
        // nodia:fin
        // nodia:si api
        let body = serde_json::json!({ "email": email, "password": PASSWORD });
        // nodia:fin
        // nodia:si web y api
        let reply = self.json("POST", "/api/v1/auth/login", &body).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        // nodia:fin
        // nodia:si no web
        //~ let reply = self.json("POST", "/api/v1/auth/register", &body).await;
        //~ assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
        // nodia:fin
        // nodia:si api
        self.token = Some(reply.json()["token"].as_str().unwrap().to_owned());
        // nodia:fin
    }
    // nodia:fin
}
