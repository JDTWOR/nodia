# Nodia

Generador de proyectos web en Rust: Axum, SQLx, PostgreSQL, Redis, Askama y HTMX. El código generado es tuyo y no depende de Nodia.

## Instalar

En Linux y macOS, sin compilar:

```sh
curl -fsSL https://raw.githubusercontent.com/JDTWOR/nodia/main/install.sh | sh
```

[`install.sh`](install.sh) descarga el binario de tu sistema, comprueba su SHA-256 y lo deja en `~/.local/bin` (se cambia con `NODIA_DIR`). Repítelo para actualizar. O compílalo:

```sh
cargo install --git https://github.com/JDTWOR/nodia
```

Los proyectos que crea necesitan Rust, Docker y `make`.

## Uso

```sh
nodia new mi-tienda --type full --accounts users --signup closed
cd mi-tienda
nodia add Cliente nombre:text teléfono:text:optional
nodia add Pedido cliente:ref:clientes total:money estado:choice:abierto,pagado
make account email=tu@correo.com
make dev
```

`nodia new` sin opciones las pregunta. El CLI está en inglés; las pantallas que genera, en español.

| Opción | Valores |
| --- | --- |
| `--type` | `api` (JSON y OpenAPI), `web` (páginas HTMX), `full` (ambos) |
| `--accounts` | `none`, `users` (sesiones en Redis; cada fila tiene dueño) |
| `--signup` | `open` (cualquiera crea su cuenta), `closed` (se crean con un comando) |

Cada recurso crea su tabla, consultas, pantallas, API y pruebas. La lista trae búsqueda y filtros por opciones, bool y referencias. El detalle de un registro muestra los que apuntan a él: en un cliente, sus pedidos. `nodia add --help` explica los tipos de campo. `--shared` hace que lo vean todas las cuentas: úsalo con el registro cerrado. `--dry-run` muestra los cambios sin escribirlos. El plural se forma en español; para nombres en inglés, indícalo con `--plural`.

Con cuentas, cada persona puede cambiar su contraseña y recuperarla por correo si defines `SMTP_URL`. En desarrollo, los correos llegan a Mailpit.

### Si vienes de la 0.3

El CLI pasó al inglés: `nuevo` es `new`, `recurso` es `add`, y cambian las opciones y los tipos de campo. Los proyectos creados antes siguen funcionando con `nodia add` y conservan sus propios comandos (`make cuenta correo=…`).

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
