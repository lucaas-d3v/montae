# API do Montaê para produção. O contexto de build é a raiz do repositório porque o catálogo fica em
# data/, fora de backend/. O .dockerignore limita o contexto ao que este arquivo copia.

FROM rust:1.97.1-slim-bookworm AS build
WORKDIR /src
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/assets ./assets
COPY backend/benches ./benches
COPY backend/src ./src
COPY backend/crates ./crates
# A API embute as consultas do banco (montae-db), verificadas no build pelo cache em backend/.sqlx: o build
# não precisa de banco nem de DATABASE_URL.
COPY backend/.sqlx ./.sqlx
ENV SQLX_OFFLINE=true
RUN cargo build --release --locked --bin montador-backend

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin montae
COPY --from=build /src/target/release/montador-backend /usr/local/bin/montador-backend
COPY data/catalog.json /app/data/catalog.json

ENV MONTADOR_CATALOG_PATH=/app/data/catalog.json \
    MONTADOR_HOST=0.0.0.0 \
    PORT=10000 \
    RUST_LOG=info

USER montae
WORKDIR /app
EXPOSE 10000
CMD ["/usr/local/bin/montador-backend"]
