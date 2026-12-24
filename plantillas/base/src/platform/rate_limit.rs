use std::{sync::LazyLock, time::Duration};

use redis::Script;

use super::{error::AppError, state::AppState};

/// Atómico: con INCR y EXPIRE por separado, un corte entre ambos deja la clave sin
/// caducidad y bloquea al usuario para siempre.
static HIT: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"local n = redis.call('INCR', KEYS[1])
          if n == 1 then redis.call('PEXPIRE', KEYS[1], ARGV[1]) end
          return n",
    )
});

/// Ventana fija. `key` identifica acción y sujeto, p. ej. `login:ip:1.2.3.4`.
pub async fn hit(state: &AppState, key: &str, max: u64, window: Duration) -> Result<(), AppError> {
    let count: u64 = HIT
        .key(state.redis_key(&format!("rate:{key}")))
        .arg(window.as_millis() as u64)
        .invoke_async(&mut state.redis.clone())
        .await?;
    if count > max {
        return Err(AppError::TooManyRequests);
    }
    Ok(())
}
