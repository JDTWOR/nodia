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

<!-- nodia:si cuentas -->
## Cuentas

<!-- nodia:si no registro -->
Nadie puede registrarse. Las cuentas se crean con un comando, que muestra una contraseña temporal:
<!-- nodia:fin -->
<!-- nodia:si registro -->
Además del registro, un comando crea cuentas y muestra su contraseña temporal:
<!-- nodia:fin -->

```sh
make cuenta correo=ana@example.com    # en desarrollo
api crear-cuenta ana@example.com      # en producción, dentro del contenedor
api nueva-clave ana@example.com       # si alguien perdió el acceso
```

En desarrollo, los correos no salen: se leen en `http://127.0.0.1` con el `MAIL_PORT` de `.env`.
<!-- nodia:si no web -->
El enlace de recuperación apunta a `APP_URL/reset?token=…`: esa página la pone tu front y envía el token a `/api/v1/auth/reset`.
<!-- nodia:fin -->

<!-- nodia:fin -->
## Añadir un recurso

```sh
nodia recurso Producto nombre:texto precio:dinero activo:bool
```

## Producción

`DATABASE_URL` es obligatoria.
<!-- nodia:si cuentas -->
También `REDIS_URL`, donde viven las sesiones. Para que cada quien recupere su contraseña por correo, define `SMTP_URL`, `MAIL_FROM` y `APP_URL`. Detrás de nginx (Dokku) añade `TRUST_PROXY=true`.
<!-- nodia:fin -->
<!-- nodia:si web y cuentas -->
No definas `COOKIE_SECURE`: por defecto exige HTTPS.
<!-- nodia:fin -->
