#!/usr/bin/env bash
# Ensaio de backup e restauração. Num servidor PostgreSQL de desenvolvimento ou de CI, cria dois bancos de
# ensaio e confere que o backup leva tudo, não só o catálogo:
#
#   1. no primeiro, migra e importa data/catalog.json; depois importa uma segunda verificação com uma mudança
#      de preço e um preço suspeito, pelo mesmo caminho da operação real, para haver histórico (eventos e
#      pontos do dia) e uma oferta suspensa;
#   2. faz o backup e restaura no segundo banco, vazio;
#   3. confere o esquema restaurado (montae-db check-schema), o catálogo publicado (exportação idêntica à da
#      origem), o conteúdo de todas as tabelas, inclusive o histórico de migrações, e que as proteções do
#      histórico continuam valendo (apagar evento é recusado).
#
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

fail() {
  echo "FALHA: $1" >&2
  exit 1
}

for db in "$source_db" "$target_db"; do
  pg "$DATABASE_URL" psql -X -q -v ON_ERROR_STOP=1 -c "CREATE DATABASE $db"
done

DATABASE_URL="$base/$source_db" "${montae_db[@]}" import-catalog data/catalog.json >/dev/null

# Segunda verificação, um minuto depois da primeira: a 1ª oferta cai 60% (suspeita) e a 2ª sobe 1%.
python3 -I - data/catalog.json "$work/segunda.json" <<'PY'
import datetime, json, sys

catalog = json.load(open(sys.argv[1], encoding="utf-8"))
def later(text):
    at = datetime.datetime.fromisoformat(text.replace("Z", "+00:00")) + datetime.timedelta(minutes=1)
    return at.astimezone(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
first, second = catalog["prices"][0], catalog["prices"][1]
first["price_cents"] = first["price_cents"] * 4 // 10
second["price_cents"] = second["price_cents"] * 101 // 100
for offer in (first, second):
    offer["observed_at"] = later(offer["observed_at"])
json.dump(catalog, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False, indent=2)
PY
DATABASE_URL="$base/$source_db" "${montae_db[@]}" import-catalog "$work/segunda.json" >"$work/segunda.log"
grep -q "1 com preço suspeito" "$work/segunda.log" || fail "a segunda importação não registrou o preço suspeito"

DATABASE_URL="$base/$source_db" tools/db/backup.sh "$work/montae.dump"
TARGET_DATABASE_URL="$base/$target_db" tools/db/restore.sh "$work/montae.dump"

DATABASE_URL="$base/$target_db" "${montae_db[@]}" check-schema >/dev/null \
  || fail "o banco restaurado não tem as migrações deste binário"
echo "ok: o esquema restaurado está em dia"

DATABASE_URL="$base/$source_db" "${montae_db[@]}" export-catalog "$work/origem.json"
DATABASE_URL="$base/$target_db" "${montae_db[@]}" export-catalog "$work/destino.json"
cmp -s "$work/origem.json" "$work/destino.json" || fail "o catálogo publicado restaurado difere do original"
echo "ok: o catálogo publicado restaurado é idêntico ao original"

# Conteúdo de todas as tabelas, linha a linha, inclusive o histórico de migrações.
digest() {
  pg "$1" psql -X -q -t -A -v ON_ERROR_STOP=1 <<'SQL'
SELECT string_agg(format('%s %s', t.table_name, (
         xpath('/row/d/text()',
               query_to_xml(format('SELECT md5(coalesce(string_agg(x::text, E''\n'' ORDER BY x::text), '''')) AS d FROM %I x',
                                   t.table_name), false, true, ''))
       )[1]::text), E'\n' ORDER BY t.table_name)
FROM information_schema.tables t
WHERE t.table_schema = 'public' AND t.table_type = 'BASE TABLE';
SQL
}
digest "$base/$source_db" >"$work/origem.digest"
digest "$base/$target_db" >"$work/destino.digest"
cmp -s "$work/origem.digest" "$work/destino.digest" || {
  diff "$work/origem.digest" "$work/destino.digest" >&2 || true
  fail "o conteúdo restaurado difere do original"
}
tables="$(wc -l <"$work/origem.digest" | tr -d ' ')"
echo "ok: as $tables tabelas foram restauradas linha a linha"

for table in offer_events price_points; do
  rows="$(pg "$base/$target_db" psql -X -q -t -A -c "SELECT count(*) FROM $table")"
  [ "$rows" -gt 0 ] || fail "o histórico restaurado em $table está vazio"
done
suspect="$(pg "$base/$target_db" psql -X -q -t -A -c "SELECT count(*) FROM offers WHERE suspect_price_cents IS NOT NULL")"
[ "$suspect" = "1" ] || fail "a oferta suspensa não voltou suspensa ($suspect)"
echo "ok: o histórico e a oferta suspensa foram restaurados"

if pg "$base/$target_db" psql -X -q -v ON_ERROR_STOP=1 -c "DELETE FROM offer_events" >/dev/null 2>&1; then
  fail "o banco restaurado aceitou apagar o histórico"
fi
echo "ok: o histórico restaurado continua só recebendo acréscimos"
echo "ensaio de backup e restauração aprovado"
