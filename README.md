# Nodia

Generador de proyectos web en Rust: Axum, SQLx, PostgreSQL, Redis, Askama y HTMX. El código generado es tuyo y no depende de Nodia.

## Instalar

En Linux x86_64, sin compilar:

```sh
mkdir -p ~/.local/bin
curl -fsSL https://github.com/JDTWOR/nodia/releases/latest/download/nodia-x86_64-unknown-linux-musl.tar.gz | tar -xz -C ~/.local/bin nodia
```

En [Releases](https://github.com/JDTWOR/nodia/releases) hay también binarios para Linux ARM y macOS, con sus sumas SHA-256. O compílalo:

```sh
cargo install --git https://github.com/JDTWOR/nodia
```

Los proyectos que crea necesitan Rust, Docker y `make`.

## Uso

```sh
nodia nuevo mi-tienda --tipo completo --cuentas usuarios --registro cerrado
cd mi-tienda
nodia recurso Cliente nombre:texto teléfono:texto:opcional
nodia recurso Pedido cliente:ref:clientes total:dinero estado:opciones:abierto,pagado
make cuenta correo=tu@correo.com
make dev
```

| Opción | Valores |
| --- | --- |
| `--tipo` | `api` (JSON y OpenAPI), `web` (páginas HTMX), `completo` (ambos) |
| `--cuentas` | `no`, `usuarios` (sesiones en Redis; cada fila tiene dueño) |
| `--registro` | `abierto` (cualquiera crea su cuenta), `cerrado` (se crean con un comando) |

Cada recurso crea su tabla, consultas, pantallas, API y pruebas. La lista trae búsqueda y filtros por opciones, bool y referencias. El detalle de un registro muestra los que apuntan a él: en un cliente, sus pedidos. `nodia recurso --help` explica los tipos de campo. `--compartido` hace que lo vean todas las cuentas: úsalo con el registro cerrado. `--simular` muestra los cambios sin escribirlos.

Con cuentas, cada persona puede cambiar su contraseña y recuperarla por correo si defines `SMTP_URL`. En desarrollo, los correos llegan a Mailpit.

## Cómo funciona

- `plantillas/base/` es un proyecto real que compila con todo activado. Los comentarios `nodia:si <condición>` y `nodia:fin` marcan lo que depende de una opción (`src/marcas.rs`). Lo que solo existe cuando algo falta va comentado con `//~`.
- `plantillas/recurso/` son plantillas MiniJinja con delimitadores `[[ ]]` y `[% %]`.
- `src/plan.rs` calcula todos los cambios antes de escribir y los deshace si algo falla.
- En el proyecto, `nodia.toml` recuerda las opciones y los recursos. No hay sincronización: tras generar, manda el código.

## Desarrollo

```sh
cargo test                                          # el generador
cd plantillas/base && cargo clippy --all-targets    # la plantilla
pruebas/matriz.sh                                   # las 9 combinaciones, compiladas y probadas
pruebas/imagen.sh                                   # la imagen Docker, construida y arrancada
```

La matriz necesita `DATABASE_URL` (con permiso para crear bases) y `REDIS_URL`. La primera ejecución compila las dependencias; las siguientes tardan cerca de un minuto.

## Licencia

[MIT](LICENSE). Los proyectos que generes son tuyos: puedes usarlos y licenciarlos como quieras.
