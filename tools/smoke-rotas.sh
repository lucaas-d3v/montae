#!/usr/bin/env bash
# Confere o status HTTP das páginas de um Montaê servido pelo Nginx: tudo o que existe responde 200 com o próprio título, e o que não
# existe responde 404 com a página "não encontrada". Só faz GET. Não toca na API.
#
# Uso: tools/smoke-rotas.sh http://127.0.0.1:18100
# Rotas novas não precisam entrar aqui: a lista vem do sitemap, e src/app/router.test.tsx garante que ele acompanha o React.
set -euo pipefail

BASE="${1:?uso: tools/smoke-rotas.sh URL_DO_SITE}"
BASE="${BASE%/}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
FAILURES=0

pass() { printf 'ok    %s\n' "$1"; }
fail() { printf 'FALHA %s\n' "$1"; FAILURES=$((FAILURES + 1)); }

fetch() {
  curl -s --path-as-is -D "$WORK/headers" -o "$WORK/body" -w '%{http_code}' "$BASE$1" || true
}
is_not_found_page() {
  grep -q '<title>Página não encontrada · Montaê</title>' "$WORK/body"
}

found() {
  local status
  status="$(fetch "$1")"
  if [ "$status" != 200 ] || is_not_found_page; then fail "$1 respondeu $status em vez da página"; fi
}
missing() {
  local status
  status="$(fetch "$1")"
  if [ "$status" = 404 ] && is_not_found_page && grep -q '<meta name="robots" content="noindex" />' "$WORK/body" \
    && ! grep -q 'rel="canonical"' "$WORK/body" && grep -q 'href="/montar/orcamento"' "$WORK/body" \
    && grep -iq '^cache-control: no-cache' "$WORK/headers"; then
    pass "404 com a página própria: $1"
  else
    fail "$1 deveria ser 404 com a página própria, sem cache e com noindex; respondeu $status"
  fi
}

[ "$(fetch /sitemap.xml)" = 200 ] || { fail "/sitemap.xml não abriu"; exit 1; }
sed -n 's#.*<loc>https\{0,1\}://[^/]*\(/[^<]*\)</loc>.*#\1#p' "$WORK/body" >"$WORK/paths"
total="$(wc -l <"$WORK/paths")"
before="$FAILURES"
while read -r path; do
  found "$path"
  [ "$path" = / ] || found "$path/"
done <"$WORK/paths"
[ "$total" -gt 50 ] || fail "o sitemap só tem $total páginas"
[ "$FAILURES" -gt "$before" ] || pass "$total páginas do sitemap, com e sem barra final"

# Links já compartilhados: query string, a lista de peças e os endereços antigos ficam fora do sitemap.
before="$FAILURES"
for path in '/?utm_source=teste' '/montar/orcamento?orcamento=300000&pecas=cpu-amd-ryzen-5-5500' '/montar/orcamento/?orcamento=300000' \
  '/montar/lista?orcamento=200000&pecas=cpu-amd-ryzen-3-3200g' '/montar/pecas?tipo=ram' '/catalogo?tipo=cpu&q=ryzen' \
  /montar /montar/ '/montar-orcamento?orcamento=300000' '/montar-manual?tipo=ram' /robots.txt /og.png; do
  found "$path"
done
[ "$FAILURES" -gt "$before" ] || pass "links com query string e endereços antigos"

for path in /pagina-que-nao-existe '/pagina-que-nao-existe?orcamento=300000' /pagina-que-nao-existe/ /catalogo/id-inexistente \
  /catalogo/id-inexistente/ /montar/outra-coisa /catalogo/cpu-amd-ryzen-5-5500/mais /img /img/ /404.html /404; do
  missing "$path"
done

status="$(fetch /assets/nao-existe-abc123.js)"
if [ "$status" = 404 ] && ! grep -iq '^cache-control:.*immutable' "$WORK/headers" && ! grep -q '<div id="root">' "$WORK/body"; then
  pass "arquivo com hash ausente é 404, sem cache longo e sem o app"
else
  fail "/assets/nao-existe-abc123.js respondeu $status"
fi

fetch / >/dev/null
for header in content-security-policy x-content-type-options referrer-policy strict-transport-security permissions-policy; do
  if grep -iq "^$header:" "$WORK/headers"; then pass "o início manda $header"; else fail "o início está sem $header"; fi
done
if grep -Eq '<link rel="canonical" href="https?://[^/"]+/" />' "$WORK/body"; then
  pass "o início tem canonical"
else
  fail "o início está sem canonical"
fi

[ "$FAILURES" -eq 0 ] || { printf '%s rota(s) com problema\n' "$FAILURES"; exit 1; }
