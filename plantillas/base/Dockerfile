# syntax=docker/dockerfile:1
FROM rust:1.100.1-slim-bookworm AS build
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --locked --release --bin api && cp target/release/api /usr/local/bin/api

# Plantillas, estáticos y migraciones van dentro del binario.
FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /usr/local/bin/api /usr/local/bin/api
# Dokku lee de aquí las comprobaciones de arranque.
COPY app.json ./
ENV HOST=0.0.0.0 PORT=3000 RUST_LOG=info
USER 10001:10001
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/api"]
