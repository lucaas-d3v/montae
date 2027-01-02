#!/usr/bin/env bash
# Constrói a imagem de produção do Render (Dockerfile.render), sobe o container e confere o que só aparece em
# execução: a configuração do nginx, o status das rotas do site, o /health pela porta pública e o limite de 2 pedidos/s por cliente
# na recomendação (429 RATE_LIMITED, sem afetar outro cliente).
#
# Uso: tools/smoke-render-image.sh [tag]
# Requer o daemon do Docker. Não publica nada: a imagem fica só na máquina.
set -euo pipefail

cd "$(dirname "$0")/.."
TAG="${1:-montae-render:smoke}"
PORT="${SMOKE_PORT:-18100}"
NAME="montae-smoke-$$"
BASE="http://127.0.0.1:${PORT}"
WORK="$(mktemp -d)"
FAILURES=0

cleanup() {
  docker rm -f "$NAME" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { printf 'ok    %s\n' "$1"; }
fail() { printf 'FALHA %s\n' "$1"; FAILURES=$((FAILURES + 1)); }

if [ "${SKIP_BUILD:-0}" != "1" ]; then
  docker build -f Dockerfile.render -t "$TAG" .
fi

if docker run --rm --entrypoint nginx "$TAG" -t >"$WORK/nginx-t.log" 2>&1; then
  pass "nginx -t aceita a configuração gerada pelo Dockerfile.render"
else
  cat "$WORK/nginx-t.log"
  fail "nginx -t recusou a configuração"
fi

docker run -d --name "$NAME" -e MONTADOR_CORS_ORIGINS=https://site.exemplo.test -p "127.0.0.1:${PORT}:10000" "$TAG" >/dev/null

status=""
for _ in $(seq 1 60); do
  status="$(curl -s -o "$WORK/health.json" -w '%{http_code}' "$BASE/health" || true)"
  [ "$status" = "200" ] && break
  sleep 0.5
done
if [ "$status" = "200" ] && grep -Eq '"status":"(ok|degraded)"' "$WORK/health.json"; then
  pass "/health responde 200 pela porta pública: $(cat "$WORK/health.json")"
else
  docker logs "$NAME" 2>&1 | tail -20
  fail "/health não respondeu 200 (último status: ${status:-nenhum})"
fi

home="$(curl -s -o "$WORK/index.html" -w '%{http_code} %{content_type}' "$BASE/")"
if [[ "$home" == 200\ text/html* ]] && grep -q '<div id="root" data-path="/">' "$WORK/index.html"; then
  pass "o site é servido pelo nginx ($home)"
else
  fail "o site não foi servido como esperado ($home)"
fi

guide="$(curl -s -o "$WORK/guide.html" -w '%{http_code} %{content_type}' "$BASE/pc-ate-4000-reais")"
if [[ "$guide" == 200\ text/html* ]] && grep -q 'rel="canonical"' "$WORK/guide.html"; then
  pass "o guia estático é servido sem extensão"
else
  fail "o guia /pc-ate-4000-reais não foi servido ($guide)"
fi

if curl -s "$BASE/catalogo/cpu-amd-ryzen-5-5500" | grep -q '<title>[^<]*Ryzen 5 5500'; then
  pass "a página de peça tem título próprio no HTML"
else
  fail "a página de peça não trouxe o título próprio"
fi

if tools/smoke-rotas.sh "$BASE"; then
  pass "status das rotas: 200 para o que existe, 404 para o resto"
else
  fail "status das rotas"
fi

# O 404 da API continua sendo o JSON do contrato, e não a página do site.
for path in /api/v1/nao-existe /r/nao-existe; do
  missing="$(curl -s -o "$WORK/missing.json" -w '%{http_code}' "$BASE$path")"
  if [ "$missing" = 404 ] && grep -q '"error_code":"NOT_FOUND"' "$WORK/missing.json"; then
    pass "$path responde 404 em JSON"
  else
    fail "$path respondeu $missing sem o JSON do contrato"
  fi
done

price_id="$(curl -s "$BASE/api/v1/catalog/components" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(next(p["id"] for c in d["components"] for p in c["prices"] if p.get("url")))')"
redirect_headers="$(curl -s -D - -o /dev/null "$BASE/r/${price_id}")"
if echo "$redirect_headers" | head -n 1 | grep -q ' 302' && echo "$redirect_headers" | grep -iq '^cache-control:.*no-store'; then
  pass "/r/${price_id} responde 302 sem cache pelo nginx"
else
  fail "/r/${price_id} não respondeu 302 no-store"
fi

# O site estático fica em outra origem: preflight e resposta precisam atravessar o nginx com os headers de CORS.
cors_origin() {
  curl -s -D - -o /dev/null "$@" | tr -d '\r' | sed -n 's/^access-control-allow-origin: //Ip'
}
preflight="$(cors_origin -X OPTIONS "$BASE/api/v1/mount/recommend" -H 'Origin: https://site.exemplo.test' \
  -H 'Access-Control-Request-Method: POST' -H 'Access-Control-Request-Headers: content-type')"
simple="$(cors_origin "$BASE/health" -H 'Origin: https://site.exemplo.test')"
stranger="$(cors_origin "$BASE/health" -H 'Origin: https://outro.exemplo.test')"
if [ "$preflight" = "https://site.exemplo.test" ] && [ "$simple" = "https://site.exemplo.test" ] && [ -z "$stranger" ]; then
  pass "CORS atravessa o nginx só para a origem de MONTADOR_CORS_ORIGINS"
else
  fail "CORS pelo nginx (preflight: '$preflight', GET: '$simple', origem estranha: '$stranger')"
fi

recommend() {
  curl -s -o "$WORK/recommend-$2.json" -w '%{http_code}' -X POST "$BASE/api/v1/mount/recommend?config_page_size=1&review_page_size=1" \
    -H 'content-type: application/json' -H "CF-Connecting-IP: $1" -d '{"budget_cents": 300000}'
}

# Todas juntas: uma por vez, cada busca pode demorar mais que o intervalo do limite, e nenhuma passaria dele.
requests=()
for attempt in $(seq 1 15); do
  recommend 203.0.113.10 "$attempt" >"$WORK/code-$attempt" &
  requests+=("$!")
done
wait "${requests[@]}"
codes=()
for attempt in $(seq 1 15); do
  codes+=("$(cat "$WORK/code-$attempt")")
done
limited=0
for attempt in $(seq 1 15); do
  if [ "${codes[$((attempt - 1))]}" = "429" ]; then
    limited=$((limited + 1))
    body="$WORK/recommend-$attempt.json"
  fi
done
if [ "$limited" -gt 0 ] && grep -q '"error_code":"RATE_LIMITED"' "$body"; then
  pass "15 recomendações juntas do mesmo cliente: $limited × 429 RATE_LIMITED (${codes[*]})"
else
  fail "nenhum 429 RATE_LIMITED em 15 recomendações juntas (${codes[*]})"
fi

other="$(recommend 203.0.113.20 other)"
if [ "$other" = "200" ]; then
  pass "outro cliente continua recebendo 200 enquanto o primeiro está limitado"
else
  fail "outro cliente recebeu $other: o limite não está separado por cliente"
fi

if [ "$FAILURES" -gt 0 ]; then
  printf '%s verificação(ões) falharam\n' "$FAILURES"
  exit 1
fi
printf 'imagem %s aprovada\n' "$TAG"
