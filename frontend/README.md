# Montaê — Frontend

Interface do Montaê, plataforma brasileira de planejamento e montagem de PCs. React 19, TypeScript e Vite, com CSS
Modules. O backend Rust em `../backend` é a fonte de verdade das regras: o frontend apresenta, não recalcula.

## Executar

Da raiz do repositório:

```bash
make install   # dependências do backend e do frontend
make dev       # backend em :8080 e frontend em :5173
```

Ou separadamente:

```bash
make run-b
cd frontend && npm run dev
```

O Vite encaminha `/api` e `/health` para `http://127.0.0.1:8080`, então não há dependência da lista de origens CORS.

| Variável | Quando | Função |
| --- | --- | --- |
| `VITE_API_BASE` | build | URL base da API, lida só em `src/api/client.ts`. Vazia usa a mesma origem. |
| `VITE_PROXY_TARGET` | dev e preview | Destino do proxy. Padrão `http://127.0.0.1:8080`. |

Em produção, sirva `dist/` abrindo `/pagina` a partir de `pagina.html`, com o `404.html` e status 404 para o resto (sem fallback para `index.html`), e ative gzip ou brotli. Defina `VITE_API_BASE` no ambiente de build
e inclua a origem do frontend em `MONTADOR_CORS_ORIGINS` no backend. Passos em `../docs/DEPLOY_RENDER.md`.

Com Docker, o `Dockerfile` e o `nginx.conf` desta pasta já fazem isso na mesma origem, sem essas variáveis. Ver
`../docs/DEPLOY_DOCKER.md`.

## Testar

```bash
npm run build      # checagem de tipos e build de produção
npm run lint       # oxlint, com no-explicit-any como erro
npm test           # unitários, componentes, integração e verificações estáticas
npm run test:e2e   # build + Playwright contra o backend Rust real
../tools/test-nginx.sh   # depois do build: nginx.conf no Nginx desta máquina, com status 200 e 404 das rotas
```

O servidor não tem lista de rotas: responde 200 só para arquivo que existe em `dist/`. Rota nova em `src/app/router.tsx`
precisa de uma página em `guides/render.ts`; `src/app/router.test.tsx` falha se faltar.

O build também desenha cada página do app com `react-dom/server` (`guides/prerender.ts` e `src/prerender.tsx`), com o catálogo
de `src/test/fixtures/catalog.json`. É o que o Google e quem está sem JavaScript leem. No navegador, `src/main.tsx` troca esse
HTML pela página viva de uma vez, sem hidratar: a bancada da sessão, a query string e o preço do dia mudam a primeira tela.

- `import.meta.env.SSR` marca o que só vale no build: todo preço leva a data, e nada é "recente" ou "de hoje".
- Conteúdo que depende da API passa por `Keep` e `Kept` (`src/components/Kept.tsx`), para não sumir enquanto ela responde.
- A CSP recusa estilo e script em linha: nada de `style` no que aparece no build. `static-checks/html.test.ts` confere.

`npm run test:e2e` sobe sozinho duas instâncias do backend (portas 18080 e 18081, esta sem catálogo) e duas do frontend
(14173 e 14174). Com a compilação do backend pronta, leva cerca de três minutos. Na primeira vez, rode
`npx playwright install chromium` se o navegador não estiver instalado.

As capturas ficam em `e2e/screenshots/<largura>/`, fora do Git. As fixtures em `src/test/fixtures/` foram capturadas do
backend real, e mocks de `fetch` existem só nos testes.

## Estrutura

```text
src/
  app/          rotas, layouts, cabeçalho e rodapé
  api/          HTTP, DTOs, guardas de resposta e erros
  features/
    build/      bancada: reducer, store, persistência, subtotal e painel
    catalog/    catálogo: store, filtros, preços, cartões e ofertas
    recommend/  recomendação: hook, cartões, explicações e comparação
  components/   componentes visuais reutilizáveis
  pages/        composição das páginas
  lib/          funções puras: dinheiro, datas, rótulos e URL
  styles/       tokens e estilos globais
  test/         fixtures e utilitários de teste
static-checks/  paleta, contraste e ausência de cor literal e de any
e2e/            testes Playwright
```

A arquitetura está em `../docs/frontend/FRONTEND_ARCHITECTURE_GUIDE.md`, os tokens em `../docs/design/DESIGN_TOKENS.md` e
as pendências em `../docs/BACKLOG.md`.
