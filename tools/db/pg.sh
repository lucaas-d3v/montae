# Funções comuns aos scripts do banco. Use com `source`.
#
# Sem as ferramentas do PostgreSQL instaladas, roda as da imagem oficial (PG_CLIENT_IMAGE, padrão
# postgres:17.6-alpine) com a rede do host. A versão do pg_dump precisa ser igual ou maior que a do servidor.
# A URL de conexão vai por variável de ambiente, nunca pela linha de comando.

PG_CLIENT_IMAGE="${PG_CLIENT_IMAGE:-postgres:17.6-alpine}"

# pg <url> <ferramenta> [argumentos...]: roda psql, pg_dump ou pg_restore contra <url>.
pg() {
  local url="$1" tool="$2"
  shift 2
  # PG_USE_DOCKER=1 força a imagem, quando a ferramenta local é de versão mais antiga que o servidor.
  if [ "${PG_USE_DOCKER:-0}" != "1" ] && command -v "$tool" >/dev/null 2>&1; then
    PGDATABASE_URL="$url" sh -c 'exec "$0" --dbname="$PGDATABASE_URL" "$@"' "$tool" "$@"
  else
    docker run --rm -i --network host -e PGDATABASE_URL="$url" -e PGCONNECT_TIMEOUT=30 \
      "$PG_CLIENT_IMAGE" sh -c 'exec "$0" --dbname="$PGDATABASE_URL" "$@"' "$tool" "$@"
  fi
}
