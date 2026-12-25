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

// nodia:si cuentas
use plantilla_app::{modules::accounts, platform::config::MailConfig};
// nodia:fin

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
    pub state: AppState,
    app: Router,
    pub cookie: Option<String>,
    pub token: Option<String>,
    /// La de la última cuenta creada con `register`.
    pub password: String,
}

impl Client {
    pub async fn new(db: &PgPool) -> Self {
        Self::with_config(db, |_| {}).await
    }

    // nodia:si cuentas
    pub async fn with_mail(db: &PgPool, smtp_url: &str) -> Self {
        let mail = MailConfig {
            smtp_url: smtp_url.to_owned(),
            from: "app@example.com".to_owned(),
            app_url: "https://app.test".to_owned(),
        };
        Self::with_config(db, |config| config.mail = Some(mail)).await
    }
    // nodia:fin

    async fn with_config(db: &PgPool, adjust: impl FnOnce(&mut Config)) -> Self {
        let mut config = Config {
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
            mail: None,
            // nodia:fin
        };
        adjust(&mut config);
        let state = AppState::with_pool(config, db.clone()).await.unwrap();
        Self {
            db: db.clone(),
            app: build_router(state.clone()),
            state,
            cookie: None,
            token: None,
            password: PASSWORD.to_owned(),
        }
    }

    /// Otro cliente, sin sesión, contra la misma app.
    pub fn other(&self) -> Self {
        Self {
            db: self.db.clone(),
            state: self.state.clone(),
            app: self.app.clone(),
            cookie: None,
            token: None,
            password: PASSWORD.to_owned(),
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
        // nodia:si registro y web
        let form = format!("email={email}&password={PASSWORD}");
        let reply = self.form("POST", "/register", &form).await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
        // nodia:fin
        // nodia:si registro y no web
        //~ let body = serde_json::json!({ "email": email, "password": PASSWORD });
        //~ let reply = self.json("POST", "/api/v1/auth/register", &body).await;
        //~ assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
        // nodia:fin
        // nodia:si no registro
        //~ self.password = accounts::create_account(&self.state, email).await.unwrap();
        // nodia:fin
        // nodia:si no registro y web
        //~ let form = format!("email={email}&password={}", self.password);
        //~ let reply = self.form("POST", "/login", &form).await;
        //~ assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
        // nodia:fin
        // nodia:si api
        let body = serde_json::json!({ "email": email, "password": self.password });
        let reply = self.json("POST", "/api/v1/auth/login", &body).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        self.token = Some(reply.json()["token"].as_str().unwrap().to_owned());
        // nodia:fin
    }

    /// Como el comando `reset-password`.
    pub async fn replace_password(&self, email: &str) -> String {
        accounts::replace_password(&self.state, email)
            .await
            .unwrap()
    }
    // nodia:fin
}
