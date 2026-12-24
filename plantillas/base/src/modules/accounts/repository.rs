use sqlx::PgPool;
use uuid::Uuid;

/// Una cuenta en un momento dado: cambiar la contraseña sube la versión.
#[derive(Clone, Copy, sqlx::FromRow)]
pub(super) struct Account {
    pub id: Uuid,
    pub session_version: i32,
}

#[derive(sqlx::FromRow)]
pub(super) struct Credentials {
    #[sqlx(flatten)]
    pub account: Account,
    pub password_hash: String,
}

/// `None` si el correo ya existe: lo decide la constraint, no una consulta previa.
pub(super) async fn create(
    db: &PgPool,
    email: &str,
    password_hash: &str,
) -> sqlx::Result<Option<Account>> {
    sqlx::query_as(
        "INSERT INTO users (id, email, password_hash) VALUES ($1, $2, $3)
         ON CONFLICT ON CONSTRAINT users_email_key DO NOTHING
         RETURNING id, session_version",
    )
    .bind(Uuid::now_v7())
    .bind(email)
    .bind(password_hash)
    .fetch_optional(db)
    .await
}

pub(super) async fn by_email(db: &PgPool, email: &str) -> sqlx::Result<Option<Credentials>> {
    sqlx::query_as("SELECT id, session_version, password_hash FROM users WHERE email = $1")
        .bind(email)
        .fetch_optional(db)
        .await
}

pub(super) async fn by_id(db: &PgPool, id: Uuid) -> sqlx::Result<Option<Credentials>> {
    sqlx::query_as("SELECT id, session_version, password_hash FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await
}

pub(super) async fn is_current(db: &PgPool, account: Account) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND session_version = $2)")
        .bind(account.id)
        .bind(account.session_version)
        .fetch_one(db)
        .await
}

/// `None` si la contraseña cambió desde que se leyó `account`.
pub(super) async fn set_password(
    db: &PgPool,
    account: Account,
    password_hash: &str,
) -> sqlx::Result<Option<Account>> {
    sqlx::query_as(
        "UPDATE users SET password_hash = $3, session_version = session_version + 1
         WHERE id = $1 AND session_version = $2
         RETURNING id, session_version",
    )
    .bind(account.id)
    .bind(account.session_version)
    .bind(password_hash)
    .fetch_optional(db)
    .await
}
