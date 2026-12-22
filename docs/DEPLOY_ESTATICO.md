# Separar o site da API no Render

No plano gratuito, o serviço dorme depois de 15 minutos sem visita e leva cerca de um minuto para voltar. Dormindo, o
`/robots.txt` responde que nada pode ser indexado ([Render](https://render.com/docs/free)). Um site estático gratuito com
as páginas, chamando a API do serviço atual, resolve os dois: a página abre na hora e o `robots.txt` é o nosso.

**Estado:** o código já aceita esse formato. Falta criar o site na conta do Render e testar.

## Criar

1. No painel: New → Static Site, repositório `lucaas-d3v/montae`, branch `main`.
2. Root Directory `frontend`; Build Command `npm ci && npm run build`; Publish Directory `dist`.
3. Variáveis do build:
   - `VITE_API_BASE` = `https://montae.onrender.com`
   - `VITE_SITE_URL` = o endereço do site estático ou o domínio próprio
4. Em Redirects/Rewrites, um rewrite de `/*` para `/index.html`. Arquivo que existe tem prioridade sobre a regra.
5. Em Headers, para `/*`:
   - `Content-Security-Policy`: `default-src 'self'; connect-src https://montae.onrender.com; img-src 'self' data:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'`
   - `X-Content-Type-Options`: `nosniff`
   - `Referrer-Policy`: `strict-origin-when-cross-origin`
6. No serviço da API, `MONTADOR_CORS_ORIGINS` = o endereço do site estático.

## Conferir antes de divulgar

- `/pc-ate-5000-reais` e `/catalogo/cpu-amd-ryzen-5-5500` abrem sem `.html` e trazem o próprio `<title>` no código da página.
  Se caírem no início, crie um rewrite para cada guia.
- Uma montagem por orçamento funciona, inclusive com a API dormindo: depois de 3 segundos aparece o aviso de espera.
- "Ver na KaBuM!" abre o anúncio. O clique passa pela API.
- `/robots.txt` mostra as nossas regras com a API dormindo.

Os guias estáticos usam `/r/{id}` no próprio domínio. No site estático, crie também um redirect de `/r/*` para
`https://montae.onrender.com/r/:splat` ou o equivalente do painel.
