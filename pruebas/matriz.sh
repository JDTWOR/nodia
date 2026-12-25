#!/usr/bin/env bash
# Genera todas las combinaciones con recursos de todos los tipos, y las revisa y prueba.
# Necesita DATABASE_URL y REDIS_URL. Uso: pruebas/matriz.sh [full-users api-none ...]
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
  # tipo-none, tipo-users (registro abierto) o tipo-closed (registro cerrado).
  casos=(full-users api-users web-users
    full-closed api-closed web-closed
    full-none api-none web-none)
fi

preparar_y_probar() {
  set -e
  local caso=$1
  local cuentas=(--accounts "${caso#*-}")
  [[ $caso != *-closed ]] || cuentas=(--accounts users --signup closed)
  "$nodia" new "demo-$caso" --path "$trabajo" --type "${caso%-*}" "${cuentas[@]}"
  cd "$trabajo/demo-$caso"
  # Recién creado, sin recursos, ya debe pasar.
  cargo fmt --all -- --check
  cargo clippy --locked --all-targets -- -D warnings
  "$nodia" add Categoría nombre:text:unique --shared
  "$nodia" add Cliente nombre:text teléfono:text:optional nota:longtext:optional
  "$nodia" add Producto nombre:text código:integer:unique precio:money costo:money:optional \
    activo:bool vence:date:optional talla:choice:s,m:optional descripción:longtext categoría:ref:categorias
  "$nodia" add OrdenCompra cliente:ref:clientes producto:ref:productos:optional \
    regalo:ref:productos:optional "estado:choice:abierta,En proceso" total:money entrega:date piezas:integer:optional
  "$nodia" add Marca visible:bool
  "$nodia" add Medida valor:integer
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
      grep -vE '^\s+(Compiling|Checking)|^  (create|change)' "$registro" | tail -"${LINEAS:-40}"
    fi
  done
}

carriles=${CARRILES:-3}
for ((n = 0; n < carriles; n++)); do carril "$n" "$carriles" & done
wait
[[ ! -e $trabajo/fallos ]]
