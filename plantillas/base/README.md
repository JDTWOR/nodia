# Plantilla App

Axum, SQLx y PostgreSQL. Generado con Nodia; el código es tuyo y no depende de él.

## Desarrollo

Requiere Rust, Docker y `make`.

```sh
make dev     # servicios y app
make test    # pruebas contra servicios reales
make check   # formato, clippy y pruebas
```

La dirección local es `http://127.0.0.1` con el `PORT` de `.env`. Las migraciones se aplican al arrancar.
<!-- nodia:si api -->

La API cuelga de `/api/v1` y su contrato está en `/api/openapi.json`.
<!-- nodia:fin -->

## Añadir un recurso

```sh
nodia recurso Producto nombre:texto precio:dinero activo:bool
```

## Producción

`DATABASE_URL` es obligatoria.
<!-- nodia:si cuentas -->
También `REDIS_URL`, donde viven las sesiones. Detrás de nginx (Dokku) añade `TRUST_PROXY=true`.
<!-- nodia:fin -->
<!-- nodia:si web y cuentas -->
No definas `COOKIE_SECURE`: por defecto exige HTTPS.
<!-- nodia:fin -->
