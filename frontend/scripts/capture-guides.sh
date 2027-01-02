#!/usr/bin/env bash
# Recaptura guides/guides.json, a fonte das páginas estáticas de busca, a partir do motor real com o catálogo do
# repositório e relógio fixo no `updated_at` do catálogo, e guides/catalog.json, a resposta do catálogo que vira o HTML das
# páginas do app. O build do frontend não tem Rust, então o resultado fica versionado. Rode sempre que o catálogo mudar:
#
#   bash scripts/capture-guides.sh
#
# Com --congelar, copia o catálogo publicado para test-data/ e recaptura de lá os guias do E2E. É só para quando uma peça nova
# ou uma regra nova precisa entrar nos testes; depois dele, rode também `bash scripts/capture-fixtures.sh`.
set -euo pipefail

cd "$(dirname "$0")/.."
source=../data guides=guides/guides.json snapshot=guides/catalog.json
if [[ "${1:-}" == --congelar ]]; then
  cp ../data/catalog.json ../data/pc-pronto.json test-data/
  source=test-data guides=test-data/guides.json snapshot=test-data/snapshot.json
elif [[ "${1:-}" == --recapturar-congelado ]]; then
  # O formato dos guias mudou, mas as peças e os preços dos testes ficam como estão.
  source=test-data guides=test-data/guides.json snapshot=test-data/snapshot.json
fi
binary="${CARGO_TARGET_DIR:-../backend/target}/release/montador-backend"
reference_time="$(node -p "JSON.parse(require('fs').readFileSync('$source/catalog.json','utf8')).updated_at")"
# As páginas de busca dizem que tudo foi conferido: kit com risco não entra nelas. O segundo servidor tem os kits, para o
# guia explicar quando a ferramenta mostra outro PC.
catalog="$(mktemp)"
node scripts/catalog-without-risk.mjs "$catalog" "$source/catalog.json"
cargo build --release --features e2e-clock --quiet --manifest-path ../backend/Cargo.toml --bin montador-backend

MONTADOR_PORT=18092 MONTADOR_CATALOG_PATH="$catalog" MONTADOR_REFERENCE_TIME="$reference_time" RUST_LOG=warn "$binary" &
server=$!
MONTADOR_PORT=18094 MONTADOR_CATALOG_PATH="$source/catalog.json" MONTADOR_REFERENCE_TIME="$reference_time" RUST_LOG=warn "$binary" &
tool=$!
trap 'kill "$server" "$tool" 2>/dev/null || true; rm -f "$catalog"' EXIT
for port in 18092 18094; do
  for _ in $(seq 1 50); do
    curl -fsS "http://127.0.0.1:$port/health" >/dev/null 2>&1 && break
    sleep 0.1
  done
done
node scripts/capture-guides.mjs http://127.0.0.1:18092 http://127.0.0.1:18094 "$source" "$guides"
curl -fsS http://127.0.0.1:18094/api/v1/catalog/components -o "$snapshot"
