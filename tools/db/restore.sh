#!/usr/bin/env bash
# Restaura um backup de tools/db/backup.sh no banco em TARGET_DATABASE_URL, que precisa existir e estar
# vazio: a restauração não sobrescreve um banco com dados.
#
# Uso: TARGET_DATABASE_URL=... tools/db/restore.sh <arquivo.dump>
set -euo pipefail
source "$(dirname "$0")/pg.sh"
: "${TARGET_DATABASE_URL:?defina TARGET_DATABASE_URL com o banco de destino, vazio}"
dump="${1:?uso: tools/db/restore.sh <arquivo.dump>}"

tables="$(pg "$TARGET_DATABASE_URL" psql -X -q -t -A -c \
  "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public'")"
if [ "$tables" != "0" ]; then
  echo "o banco de destino já tem $tables tabela(s); restaure num banco vazio" >&2
  exit 1
fi
pg "$TARGET_DATABASE_URL" pg_restore --no-owner --no-privileges --exit-on-error <"$dump"
echo "backup restaurado"
