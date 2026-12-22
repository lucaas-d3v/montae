#!/usr/bin/env bash
# Sobe o Nginx desta máquina com frontend/nginx.conf e frontend/dist e confere o status das rotas. Não precisa de Docker
# nem da API. Rode `npm run build` em frontend/ antes.
#
# Uso: tools/test-nginx.sh
set -euo pipefail

cd "$(dirname "$0")/.."
PORT="${NGINX_TEST_PORT:-18110}"
WORK="$(mktemp -d)"
[ -f frontend/dist/404.html ] || { echo "frontend/dist sem o build: rode npm run build em frontend/" >&2; exit 1; }

cleanup() {
  if [ -f "$WORK/nginx.pid" ]; then kill "$(cat "$WORK/nginx.pid")" 2>/dev/null || true; fi
  rm -rf "$WORK"
}
trap cleanup EXIT

# Copiado porque, como root, os processos do Nginx rodam com um usuário que pode não ler a pasta do projeto.
cp -r frontend/dist "$WORK/html"
chmod -R a+rX "$WORK"
sed -e "s#/tmp/#${WORK}/#" -e "s#/var/log/nginx/#${WORK}/#" \
  -e "s#listen 8080;#listen 127.0.0.1:${PORT};#" -e "s#root /usr/share/nginx/html;#root ${WORK}/html;#" frontend/nginx.conf >"$WORK/nginx.conf"
grep -q "127.0.0.1:${PORT}" "$WORK/nginx.conf" && grep -q "root ${WORK}/html" "$WORK/nginx.conf"

nginx -e "$WORK/error.log" -c "$WORK/nginx.conf"
tools/smoke-rotas.sh "http://127.0.0.1:${PORT}"
