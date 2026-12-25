.PHONY: setup up down dev account fmt lint test check image

setup:
	@test -f .env || cp .env.example .env

up: setup
	docker compose up -d --wait

down:
	docker compose down

dev: up
	@. ./.env; echo "App:   http://127.0.0.1:$$PORT"
# nodia:si api
	@. ./.env; echo "API:   http://127.0.0.1:$$PORT/api/openapi.json"
# nodia:fin
# nodia:si cuentas
	@. ./.env; echo "Mail:  http://127.0.0.1:$$MAIL_PORT"
# nodia:fin
	cargo run --bin api

# nodia:si cuentas
# make account email=ana@example.com
account: up
	@test -n "$(email)" || { echo "usage: make account email=ana@example.com"; exit 1; }
	cargo run --quiet --bin api -- create-account "$(email)"
# nodia:fin

fmt:
	cargo fmt --all

lint:
	cargo clippy --locked --all-targets -- -D warnings

# Los tests crean su propia base por caso; necesitan los servicios arriba.
test: up
	set -a; . ./.env; set +a; cargo test --locked

check:
	cargo fmt --all -- --check
	$(MAKE) lint
	$(MAKE) test

image:
	docker build -t plantilla-app:local .
