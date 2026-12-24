//! Pruebas HTTP contra servicios reales. `#[sqlx::test]` crea una base migrada por caso,
//! así que corren en paralelo. Sin sus variables de entorno fallan: nunca quedan en verde
//! sin haber probado nada.

mod base;
mod client;

// nodia:si cuentas
mod accounts;
// nodia:fin
// nodia:pruebas
