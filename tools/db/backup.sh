#!/usr/bin/env bash
# Backup lógico do banco em DATABASE_URL: pg_dump no formato custom, já comprimido, restaurável com
# tools/db/restore.sh. Use a conexão direta, não a do pooler: pg_dump não funciona em modo de transação.
#
# Uso: DATABASE_URL=... tools/db/backup.sh <arquivo.dump>
set -euo pipefail
source "$(dirname "$0")/pg.sh"
: "${DATABASE_URL:?defina DATABASE_URL}"
out="${1:?uso: tools/db/backup.sh <arquivo.dump>}"

pg "$DATABASE_URL" pg_dump --format=custom --no-owner --no-privileges >"$out"
printf 'backup gravado em %s (%s bytes)\n' "$out" "$(wc -c <"$out" | tr -d ' ')"
