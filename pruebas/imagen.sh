#!/usr/bin/env bash
# Construye la imagen Docker de un proyecto generado y comprueba que arranca, crea cuentas
# y deja entrar. Necesita Docker y curl.
set -euo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
trabajo=$(mktemp -d)
nombre=nodia-imagen-$$
proyecto=$trabajo/$nombre
limpiar() {
  docker rm -f "$nombre" >/dev/null 2>&1 || true
  [[ ! -d $proyecto ]] || (cd "$proyecto" && docker compose down -v >/dev/null 2>&1) || true
  docker image rm "$nombre:local" >/dev/null 2>&1 || true
  rm -rf "$trabajo"
}
trap limpiar EXIT

cargo build --quiet --manifest-path "$raiz/Cargo.toml"
"${CARGO_TARGET_DIR:-$raiz/target}/debug/nodia" nuevo "$nombre" --en "$trabajo" \
  --tipo completo --cuentas usuarios --registro cerrado
cd "$proyecto"
make up & servicios=$!
make image
wait "$servicios"

# Red del equipo: así valen las direcciones de .env.
docker run -d --name "$nombre" --network host --env-file .env "$nombre:local" >/dev/null
puerto=$(sed -n 's/^PORT=//p' .env)
url=http://127.0.0.1:$puerto
curl -fsS --retry 20 --retry-delay 1 --retry-all-errors -o /dev/null "$url/health/ready"

clave=$(docker exec "$nombre" api crear-cuenta ana@example.com | sed -n 's/^Contraseña temporal.*: //p')
estado=$(curl -sS -o /dev/null -w '%{http_code}' -H 'content-type: application/json' \
  --data "{\"email\":\"ana@example.com\",\"password\":\"$clave\"}" "$url/api/v1/auth/login")
[[ $estado == 200 ]] || { echo "no deja entrar: $estado"; docker logs "$nombre"; exit 1; }

# Debe apagarse al recibir SIGTERM, no esperar a que Docker lo mate.
docker stop -t 10 "$nombre" >/dev/null
[[ $(docker inspect -f '{{.State.ExitCode}}' "$nombre") == 0 ]] || { echo "no se apagó limpio"; exit 1; }
echo "OK  imagen de $(docker image inspect -f '{{.Size}}' "$nombre:local" | awk '{printf "%.0f MB", $1/1e6}')"
