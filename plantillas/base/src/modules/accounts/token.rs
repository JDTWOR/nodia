//! Tokens aleatorios que apuntan a una cuenta en Redis: sesiones y enlaces de recuperación.
//! Redis solo guarda su hash: quien lo lea no puede suplantar a nadie.

use redis::AsyncCommands;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::repository::{self, Account};
use crate::platform::state::AppState;

pub(super) fn generate() -> String {
    // Dos UUIDv4: 244 bits del generador del sistema operativo.
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub(super) async fn create(
    state: &AppState,
    kind: &str,
    account: Account,
    seconds: u64,
) -> anyhow::Result<String> {
    let token = generate();
    let value = format!("{}:{}", account.id, account.session_version);
    let _: () = state
        .redis
        .clone()
        .set_ex(key(state, kind, &token), value, seconds)
        .await?;
    Ok(token)
}

/// `None` si no existe, caducó o la contraseña cambió después de crearlo.
pub(super) async fn find(
    state: &AppState,
    kind: &str,
    token: &str,
) -> anyhow::Result<Option<Account>> {
    let value: Option<String> = state.redis.clone().get(key(state, kind, token)).await?;
    let account = value.as_deref().and_then(|value| {
        let (id, version) = value.split_once(':')?;
        Some(Account {
            id: id.parse().ok()?,
            session_version: version.parse().ok()?,
        })
    });
    Ok(match account {
        Some(account) if repository::is_current(&state.db, account).await? => Some(account),
        _ => None,
    })
}

pub(super) async fn revoke(state: &AppState, kind: &str, token: &str) -> anyhow::Result<()> {
    let _: () = state.redis.clone().del(key(state, kind, token)).await?;
    Ok(())
}

fn key(state: &AppState, kind: &str, token: &str) -> String {
    let hash: String = Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    state.redis_key(&format!("{kind}:{hash}"))
}
