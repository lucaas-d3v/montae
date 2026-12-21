#!/usr/bin/env bash
# Recaptura guides/guides.json, a fonte das páginas estáticas de busca, a partir do motor real com o catálogo do
# repositório. O build do frontend não tem Rust, então o resultado fica versionado. Rode sempre que o catálogo mudar:
#
#   bash scripts/capture-guides.sh
set -euo pipefail

cd "$(dirname "$0")/.."
binary="${CARGO_TARGET_DIR:-../backend/target}/release/montador-backend"
cargo build --release --quiet --manifest-path ../backend/Cargo.toml

MONTADOR_PORT=18092 MONTADOR_CATALOG_PATH=../data/catalog.json RUST_LOG=warn "$binary" &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
for _ in $(seq 1 50); do
  curl -fsS http://127.0.0.1:18092/health >/dev/null 2>&1 && break
  sleep 0.1
done
node scripts/capture-guides.mjs http://127.0.0.1:18092
