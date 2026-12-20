#!/usr/bin/env bash
# Recaptura as fixtures de src/test/fixtures/ a partir do backend Rust real, com o catálogo do repositório.
# Os estados de frescor dependem do dia da captura: rode de novo quando o contrato ou o catálogo mudar.
#
#   bash scripts/capture-fixtures.sh
set -euo pipefail

cd "$(dirname "$0")/.."
fixtures=src/test/fixtures
binary=../backend/target/release/montador-backend
with_catalog=http://127.0.0.1:18090
without_catalog=http://127.0.0.1:18091

cargo build --release --quiet --manifest-path ../backend/Cargo.toml

MONTADOR_PORT=18090 RUST_LOG=warn "$binary" &
first=$!
MONTADOR_PORT=18091 MONTADOR_CATALOG_PATH=/nonexistent/catalog.json RUST_LOG=warn "$binary" &
second=$!
trap 'kill "$first" "$second" 2>/dev/null || true' EXIT

for base in "$with_catalog" "$without_catalog"; do
  for _ in $(seq 1 50); do
    curl -fsS "$base/health" >/dev/null 2>&1 && break
    sleep 0.1
  done
done

get() { curl -sS "$1" -o "$fixtures/$2"; }
post() { curl -sS -X POST -H 'content-type: application/json' --data "$2" "$1" -o "$fixtures/$3"; }

get "$with_catalog/health" health.json
get "$with_catalog/api/v1/catalog/components" catalog.json
get "$without_catalog/api/v1/catalog/components" catalog-unavailable.json
get "$with_catalog/rota-inexistente" error-not-found.json
post "$with_catalog/api/v1/mount/recommend?config_page_size=3&review_page_size=3" '{"budget_cents":300000}' recommend-300000.json
post "$with_catalog/api/v1/mount/recommend?config_page_size=3&review_page_size=3" '{"budget_cents":100000}' recommend-100000-review-only.json
post "$without_catalog/api/v1/mount/recommend" '{"budget_cents":300000}' error-no-config-match.json
post "$with_catalog/api/v1/mount/compare" '{}' error-not-implemented.json
post "$with_catalog/api/v1/mount/recommend" '{"budget_cents":-1,"foo":1}' error-validation.json

echo "Fixtures recapturadas em $fixtures."
