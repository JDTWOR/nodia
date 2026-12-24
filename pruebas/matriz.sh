#!/usr/bin/env bash
# Genera todas las combinaciones con recursos de todos los tipos, y las revisa y prueba.
# Necesita DATABASE_URL y REDIS_URL. Uso: pruebas/matriz.sh [tipo-cuentas ...]
set -euo pipefail

: "${DATABASE_URL:?}" "${REDIS_URL:?}"
raiz=$(cd "$(dirname "$0")/.." && pwd)
trabajo=$(mktemp -d)
trap 'rm -rf "$trabajo"' EXIT
cargo build --quiet --manifest-path "$raiz/Cargo.toml"
nodia=${CARGO_TARGET_DIR:-$raiz/target}/debug/nodia
destino=${MATRIZ_TARGET:-$raiz/target/matriz}

casos=("$@")
if [[ ${#casos[@]} -eq 0 ]]; then
  # tipo-no, tipo-usuarios (registro abierto) o tipo-cerrado (registro cerrado).
  casos=(completo-usuarios api-usuarios web-usuarios
    completo-cerrado api-cerrado web-cerrado
    completo-no api-no web-no)
fi

preparar_y_probar() {
  set -e
  local caso=$1
  local cuentas=(--cuentas "${caso#*-}")
  [[ $caso != *-cerrado ]] || cuentas=(--cuentas usuarios --registro cerrado)
  "$nodia" nuevo "demo-$caso" --en "$trabajo" --tipo "${caso%-*}" "${cuentas[@]}"
  cd "$trabajo/demo-$caso"
  # Recién creado, sin recursos, ya debe pasar.
  cargo fmt --all -- --check
  cargo clippy --locked --all-targets -- -D warnings
  "$nodia" recurso Categoría nombre:texto:unico --compartido
  "$nodia" recurso Cliente nombre:texto teléfono:texto:opcional nota:parrafo:opcional
  "$nodia" recurso Producto nombre:texto código:entero:unico precio:dinero costo:dinero:opcional \
    activo:bool vence:fecha:opcional talla:opciones:s,m:opcional descripción:parrafo categoría:ref:categorias
  "$nodia" recurso OrdenCompra cliente:ref:clientes producto:ref:productos:opcional \
    regalo:ref:productos:opcional "estado:opciones:abierta,En proceso" total:dinero entrega:fecha piezas:entero:opcional
  "$nodia" recurso Marca visible:bool
  "$nodia" recurso Medida valor:entero
  cargo fmt --all -- --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked --no-run
  # Por turnos: SQLx nombra sus bases según el test, y se repiten entre proyectos.
  flock "$trabajo/turno" cargo test --locked
}

# Cada carril tiene su propia carpeta de compilación y reutiliza las dependencias entre casos.
carril() {
  local numero=$1 total=$2 i caso inicio registro
  export CARGO_TARGET_DIR=$destino-$numero
  for ((i = numero; i < ${#casos[@]}; i += total)); do
    caso=${casos[i]} inicio=$SECONDS registro=$trabajo/${casos[i]}.log
    # Proceso aparte: dentro de un `if`, Bash ignora `set -e`.
    (preparar_y_probar "$caso") >"$registro" 2>&1 &
    if wait $!; then
      echo "OK     $caso  $((SECONDS - inicio)) s  $(grep -oE '[0-9]+ passed' "$registro" | paste -sd' ')"
    else
      echo "FALLA  $caso" | tee -a "$trabajo/fallos"
      grep -vE '^\s+(Compiling|Checking)|^  (crear|cambiar)' "$registro" | tail -"${LINEAS:-40}"
    fi
  done
}

carriles=${CARRILES:-3}
for ((n = 0; n < carriles; n++)); do carril "$n" "$carriles" & done
wait
[[ ! -e $trabajo/fallos ]]
