#!/usr/bin/env bash
# Ensaio de backup e restauração. Num servidor PostgreSQL de desenvolvimento ou de CI, cria dois bancos
# de ensaio: no primeiro, migra, importa data/catalog.json e grava uma linha de histórico; faz o backup;
# restaura no segundo; exporta o catálogo dele e compara com o arquivo, byte a byte, e confere o histórico.
# Os dois bancos são apagados no fim.
#
# Uso: DATABASE_URL=<servidor onde o usuário pode criar bancos> tools/db/drill.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
source tools/db/pg.sh
: "${DATABASE_URL:?defina DATABASE_URL (por exemplo, o banco de make db-up)}"

base="${DATABASE_URL%/*}"
source_db="montae_ensaio_origem_$$"
target_db="montae_ensaio_destino_$$"
work="$(mktemp -d)"
# SQLX_OFFLINE: compila pelas consultas de backend/.sqlx, sem validar contra o banco de ensaio ainda vazio.
montae_db=(env SQLX_OFFLINE=true cargo run --quiet --manifest-path backend/Cargo.toml -p montae-db --bin montae-db --)

cleanup() {
  for db in "$source_db" "$target_db"; do
    pg "$DATABASE_URL" psql -X -q -c "DROP DATABASE IF EXISTS $db" >/dev/null 2>&1 || true
  done
  rm -rf "$work"
}
trap cleanup EXIT

for db in "$source_db" "$target_db"; do
  pg "$DATABASE_URL" psql -X -q -v ON_ERROR_STOP=1 -c "CREATE DATABASE $db"
done

DATABASE_URL="$base/$source_db" "${montae_db[@]}" import-catalog data/catalog.json
pg "$base/$source_db" psql -X -q -v ON_ERROR_STOP=1 -c \
  "INSERT INTO offer_events (offer_id, kind, price_cents, occurred_at)
   SELECT id, 'price_changed', price_cents, observed_at FROM offers ORDER BY catalog_position LIMIT 1"

DATABASE_URL="$base/$source_db" tools/db/backup.sh "$work/montae.dump"
TARGET_DATABASE_URL="$base/$target_db" tools/db/restore.sh "$work/montae.dump"

DATABASE_URL="$base/$target_db" "${montae_db[@]}" export-catalog "$work/exportado.json"
if cmp -s data/catalog.json "$work/exportado.json"; then
  echo "ok: o catálogo restaurado é idêntico a data/catalog.json"
else
  echo "FALHA: o catálogo restaurado difere de data/catalog.json" >&2
  exit 1
fi
events="$(pg "$base/$target_db" psql -X -q -t -A -c "SELECT count(*) FROM offer_events")"
if [ "$events" = "1" ]; then
  echo "ok: o histórico foi restaurado"
else
  echo "FALHA: histórico restaurado com $events linha(s), esperado 1" >&2
  exit 1
fi
echo "ensaio de backup e restauração aprovado"
