# Separar o site da API no Render

No plano gratuito, o serviço dorme depois de 15 minutos sem visita e leva cerca de um minuto para voltar. Dormindo, o
`/robots.txt` responde que nada pode ser indexado ([Render](https://render.com/docs/free)). Um site estático gratuito com
as páginas, chamando a API do serviço atual, resolve os dois: a página abre na hora e o `robots.txt` é o nosso.

**Estado:** o código aceita esse formato e o E2E o testa (`frontend/e2e/static-site.spec.ts`), com os headers e as regras
lidos das tabelas deste guia. Falta criar o site na conta do Render.

## Antes de começar

O serviço da API precisa estar no ar com a versão de `Dockerfile.render` que repassa o header `Origin`. Nas anteriores, o
Nginx o apagava e o navegador recusava toda chamada vinda de outro endereço, qualquer que fosse a variável de CORS.

## Criar

### 1. O site estático

No [painel](https://dashboard.render.com), New → Static Site, repositório `lucaas-d3v/montae`:

| Campo | Valor |
| --- | --- |
| Name | `montae-site` |
| Branch | `main` |
| Root Directory | `frontend` |
| Build Command | `npm ci --include=dev && npm run build` |
| Publish Directory | `dist` (relativo ao Root Directory) |

Em Environment Variables, ainda na criação:

| Variável | Valor |
| --- | --- |
| `VITE_API_BASE` | `https://montae.onrender.com` |
| `NODE_VERSION` | `22.23.2`, a mesma do CI. Sem ela, o Render usa a versão padrão dele, que muda com o tempo |

Crie o site e anote o endereço que o Render mostrar no topo da página, como `https://montae-site.onrender.com`. Ele pode vir
com um sufixo. Nos próximos passos, esse endereço é o `ENDERECO_DO_SITE`: com `https://` e sem barra no final.

### 2. O endereço público

No site estático, em Environment, acrescente a variável e salve com **Save, rebuild, and deploy**:

| Variável | Valor |
| --- | --- |
| `VITE_SITE_URL` | `ENDERECO_DO_SITE` |

Para contar visitas, acrescente também `VITE_GOATCOUNTER` com o valor `lucaas-d3v`, o código do Montaê no
[GoatCounter](https://lucaas-d3v.goatcounter.com). É opcional: sem ela, nada é contado. O texto de `/privacidade` acompanha.

As variáveis `VITE_` entram nos arquivos durante o build. Mudou uma, precisa de build novo.

### 3. Rotas: nenhuma regra

Deixe Redirects/Rewrites vazio. O build gera um arquivo para cada rota do app, peça e guia, e um `404.html` para o resto, então
o Render já responde 200 para o que existe e 404 para o que não existe.

Não crie a regra `/*` → `/index.html`, comum em apps React: com ela, todo endereço errado abre o início com status 200, e o
Google passa a guardar páginas que não existem. Também não crie regra para `/r/`: com `VITE_API_BASE` definida, os botões de
loja já apontam para a API, no app e nos guias.

### 4. Os headers

No site estático, em Headers. O caminho `/*` vale para todas as páginas, inclusive as de dentro de pastas
([Render](https://render.com/docs/static-site-headers)):

| Path | Name | Value |
| --- | --- | --- |
| `/*` | `Content-Security-Policy` | `default-src 'self'; connect-src https://montae.onrender.com; img-src 'self' data: https://*.goatcounter.com; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'` |
| `/*` | `X-Content-Type-Options` | `nosniff` |
| `/*` | `Referrer-Policy` | `strict-origin-when-cross-origin` |
| `/*` | `Strict-Transport-Security` | `max-age=31536000` |
| `/*` | `Permissions-Policy` | `camera=(), microphone=(), geolocation=()` |

O endereço em `connect-src` é o de `VITE_API_BASE`. Se um mudar, mude o outro.

### 5. O serviço da API

No serviço `montae`, em Environment, acrescente as duas e salve com **Save, rebuild, and deploy**:

| Variável | Valor | Para quê |
| --- | --- | --- |
| `MONTADOR_CORS_ORIGINS` | `ENDERECO_DO_SITE` | Libera o site a chamar a API. Aceita vários, separados por vírgula, sem curinga nem caminho. Valor inválido impede a API de iniciar |
| `VITE_SITE_URL` | `ENDERECO_DO_SITE` | O serviço continua servindo uma cópia do site. Com isso, o canonical e o sitemap da cópia apontam para o site estático |

## Conferir antes de divulgar

Troque o endereço na primeira linha e rode:

```bash
SITE=https://montae-site.onrender.com
API=https://montae.onrender.com
curl -s $SITE/robots.txt                                              # Disallow: /r/ e Sitemap com o endereço do site
curl -s $SITE/sitemap.xml | grep -c "<loc>$SITE/"                     # maior que zero
curl -s $SITE/pc-ate-4000-reais | grep -o '<title>[^<]*'              # PC até R$ 4.000: ...
curl -s $SITE/pc-ate-4000-reais | grep -o "$API/r/[^\"]*" | head -1    # link de loja na API
curl -s $SITE/catalogo/cpu-amd-ryzen-5-5500 | grep -o '<title>[^<]*'  # Ryzen 5 5500: preço e ficha
curl -s $SITE/catalogo/cpu-amd-ryzen-5-5500 | grep -o '<h1[^<]*'       # Ryzen 5 5500, já no HTML
for p in /guias /montar /montar/orcamento /montar/lista /catalogo /catalogo/; do curl -s -o /dev/null -w "%{http_code} $p\n" $SITE$p; done  # 200 em todas
for p in /nao-existe /catalogo/nao-existe; do curl -s -w "\n%{http_code} $p\n" $SITE$p | grep -o '<title>[^<]*\|^404 .*'; done  # Página não encontrada e 404
curl -sI $SITE/ | grep -i content-security-policy
curl -s -m 90 -o /dev/null -D - -H "Origin: $SITE" $API/health | grep -i access-control-allow-origin  # o endereço do site
```

No navegador:

- Uma montagem por orçamento conclui.
- "Ver na KaBuM!" abre o anúncio, no resultado e em um guia.
- Abrir um guia chama `/health` da API: ela acorda enquanto a pessoa lê, antes do toque em "Ver na loja".
- Depois de 15 minutos sem visita, a home abre na hora. Ao montar, o aviso "Acordando o servidor" surge em 3 segundos e a
  montagem conclui em cerca de um minuto. O teste local simula a demora, mas não o que o Render responde enquanto acorda.

### Se uma página que existe responder 404

A documentação do Render não diz se `/pagina` abre `pagina.html`, nem fala do `404.html`. Em 22/12/2026, o site de exemplo do
próprio Render fazia os dois: abria a mesma página
[com](https://jekyll.onrender.com/jekyll/update/2019/01/04/welcome-to-jekyll.html) e
[sem](https://jekyll.onrender.com/jekyll/update/2019/01/04/welcome-to-jekyll) a extensão, também com barra no final, e
respondia status 404 com o `404.html` do site em um [endereço que não existe](https://jekyll.onrender.com/nao-existe). Se
aqui os guias, `/montar` ou `/catalogo` não abrirem, crie esta regra, que vale para todas as páginas:

| Source | Destination | Action |
| --- | --- | --- |
| `/*` | `/*.html` | Rewrite |

Ela só troca o arquivo servido, então confira de novo o status 404 depois de criá-la.

## Domínio próprio

Adicione o domínio ao site estático, em Settings → Custom Domains. Depois troque `VITE_SITE_URL` nos dois serviços e
acrescente o domínio a `MONTADOR_CORS_ORIGINS`, mantendo o endereço `onrender.com` enquanto ele estiver no ar. `www` e o
domínio sem `www` são origens diferentes.

## Limites conhecidos

O Render também abre o `404.html` pelo próprio endereço, `/404`, com status 200. A página leva `noindex`, então não vai para o
Google.

O limite de consultas por visitante é do Nginx, e a resposta 429 dele não leva CORS. No site estático, quem passar do limite
vê o erro de conexão em vez de "Muitas consultas seguidas".

## Desfazer

Apague o site estático. O serviço `montae` continua servindo o site completo. Tire dele `VITE_SITE_URL` e
`MONTADOR_CORS_ORIGINS` e salve com **Save, rebuild, and deploy**.

## Avisar os buscadores

Depois de publicar página nova ou mudada, rode `python3 tools/indexnow.py --enviar`. Ele avisa o Bing e outros buscadores que usam o
IndexNow, sem conta. O Google não participa: para ele, cadastre o sitemap no Search Console. Se o domínio mudar, troque `SITE` no
script.
