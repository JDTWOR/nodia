.PHONY: setup up down dev cuenta fmt lint test check image

setup:
	@test -f .env || cp .env.example .env

up: setup
	docker compose up -d --wait

down:
	docker compose down

dev: up
	cargo run --bin api

# nodia:si cuentas
# make cuenta correo=ana@example.com
cuenta: up
	cargo run --quiet --bin api -- crear-cuenta "$(correo)"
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
