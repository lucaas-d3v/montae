#!/usr/bin/env bash
# Recaptura as fixtures de src/test/fixtures/ a partir do backend Rust real, com o catálogo congelado de test-data/
# e relógio fixo no `updated_at` dele. Rode quando o contrato da API mudar, ou depois de `capture-guides.sh --congelar`.
# Preço novo no catálogo publicado não mexe aqui: os testes de tela não dependem dele.
#
#   bash scripts/capture-fixtures.sh
set -euo pipefail

cd "$(dirname "$0")/.."
fixtures=src/test/fixtures
binary="${CARGO_TARGET_DIR:-../backend/target}/release/montador-backend"
with_catalog=http://127.0.0.1:18090
without_catalog=http://127.0.0.1:18091
# As recomendações comuns, sem os kits de risco, que ganhariam em todos os orçamentos.
without_risk=http://127.0.0.1:18093
catalog="$(mktemp)"
node scripts/catalog-without-risk.mjs "$catalog" test-data/catalog.json
reference_time="$(node -e "console.log(JSON.parse(require('fs').readFileSync('test-data/catalog.json','utf8')).updated_at)")"

cargo build --release --features e2e-clock --quiet --manifest-path ../backend/Cargo.toml

MONTADOR_PORT=18090 MONTADOR_CATALOG_PATH=test-data/catalog.json MONTADOR_REFERENCE_TIME="$reference_time" RUST_LOG=warn "$binary" &
first=$!
MONTADOR_PORT=18091 MONTADOR_CATALOG_PATH=/nonexistent/catalog.json MONTADOR_REFERENCE_TIME="$reference_time" RUST_LOG=warn "$binary" &
second=$!
MONTADOR_PORT=18093 MONTADOR_CATALOG_PATH="$catalog" MONTADOR_REFERENCE_TIME="$reference_time" RUST_LOG=warn "$binary" &
third=$!
trap 'kill "$first" "$second" "$third" 2>/dev/null || true; rm -f "$catalog"' EXIT

for base in "$with_catalog" "$without_catalog" "$without_risk"; do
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
post "$without_risk/api/v1/mount/recommend?config_page_size=3&review_page_size=3" '{"budget_cents":500000}' recommend-500000.json
post "$without_risk/api/v1/mount/recommend?config_page_size=3&review_page_size=3" '{"budget_cents":100000}' recommend-100000-review-only.json
post "$with_catalog/api/v1/mount/recommend?config_page_size=1&review_page_size=1" '{"budget_cents":90000}' recommend-90000-kit.json
post "$without_catalog/api/v1/mount/recommend" '{"budget_cents":300000}' error-no-config-match.json
post "$with_catalog/api/v1/mount/compare" '{}' error-not-implemented.json
post "$with_catalog/api/v1/mount/recommend" '{"budget_cents":-1,"foo":1}' error-validation.json

echo "Fixtures recapturadas em $fixtures."
