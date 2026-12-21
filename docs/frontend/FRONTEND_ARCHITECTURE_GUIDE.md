# Montaê — Frontend Architecture Guide

## Princípios

- O backend Rust decide; o frontend apresenta. Compatibilidade, adequação da fonte, recomendação e ranking nunca são
  recalculados em TypeScript.
- Desconhecido continua desconhecido. Nenhum dado ausente vira selo verde, preço ou disponibilidade.
- Contratos reais: `src/api/dto.ts` espelha `backend/src/api/dto.rs` e `docs/API_CONTRACT.md`, e toda resposta passa por
  `src/api/guards.ts`.
- Nada de dados fictícios em runtime. Mocks existem só nos testes.

## Camadas

Dependências só para baixo, sem ciclos: `pages` → `features` → `components/ui`, `api`, `lib`.

| Camada | Responsabilidade |
| --- | --- |
| `app/` | Rotas (`createBrowserRouter`, com `lazy` por rota), layouts, foco na troca de página |
| `pages/` | Composição e leitura ou escrita da URL |
| `features/build` | Bancada: `buildReducer`, store externo, persistência versionada, subtotal e `BuildPanel` |
| `features/catalog` | `catalogStore`, filtros client-side, estado do preço, `CatalogBrowser`, `OfferList` |
| `features/recommend` | `useRecommend`, `recommendClient`, `ConfigCard`, `ConfigWhy`, `CompareView` |
| `components/ui` | Botão, abas, campo, alerta, selo de estado e outros, sem conhecimento de domínio |
| `api/` | `client` (timeout, cancelamento, normalização), `endpoints`, `dto`, `guards`, `errors` |
| `lib/` | Funções puras: centavos, datas, rótulos, URL |

## Estado

| Tipo | Onde | Persistência |
| --- | --- | --- |
| Bancada | `buildStore` com `useSyncExternalStore`; `useBuildSelector` observa só a fatia usada | `sessionStorage`, chave `montae.build`, com versão |
| Catálogo | `catalogStore`: uma carga por sessão, requisição única entre consumidores, falha não fica guardada | Memória |
| Recomendação | `useRecommend`: cancela a consulta anterior, compartilha consultas idênticas, cache LRU de 5 minutos | Memória |
| Filtros, orçamento, páginas, configuração expandida | URL | URL |
| Formulário e abertura de painéis | Estado local | Nenhuma |

Não há Zustand nem TanStack Query: são dois endpoints de dados, e os stores acima têm poucas dezenas de linhas.

## Integração com o backend

| Uso | Endpoint |
| --- | --- |
| Estado do motor no rodapé | `GET /health` |
| Catálogo, bancada, detalhes, preço por peça | `GET /api/v1/catalog/components` |
| Recomendações | `POST /api/v1/mount/recommend`, com `budget_cents` e paginação independente |

`/api/v1/mount/compare` responde `501` e não é usado: a comparação acontece no navegador, sobre o que já foi carregado.
`must_use_existing` leva os ids do parâmetro `pecas` de `/montar/orcamento`; o fluxo por peças monta esse endereço com a bancada.

Erros seguem `{ error_code, message, details }`. `describeFailure` traduz cada caso em título, descrição, ação de
recuperação e erros por campo. Diagnósticos técnicos, como caminhos do servidor, ficam em "Detalhes técnicos".

## Regras derivadas no cliente

São só apresentação, a partir de campos da API, e cada uma tem teste:

- **Subtotal da bancada:** soma em centavos dos preços em BRL, rotulada como soma de preços registrados.
- **Preço desatualizado no catálogo:** `agora - observado > catalog.max_price_age_days`, mesma comparação do backend. Nas
  configurações, vale o que o motor devolve em `stale_price_component_ids`.
- **Diferença para o orçamento:** orçamento menos `total_price_cents`.
- **Coincidências com a bancada:** contagem de ids iguais.
- **Sugestão de orçamento:** sempre um `total_price_cents` devolvido pelo backend.

## Imagens

`ComponentImage` usa os SVGs de categoria em `public/img/products/`. `image_url` não é exibido, porque as fotos não têm
autorização de redistribuição comprovada (B6). `image_source_url` e `image_verified_at` aparecem na página do componente.

## Desempenho

Code splitting por rota. Listas longas entram em lotes de 24 linhas com `startTransition`, para a primeira pintura ser
leve. Não há virtualização: ao final, todas as linhas estão no documento. A altura mínima do conteúdo evita deslocamento
do rodapé durante o carregamento. Resultados medidos em `FRONTEND_REBUILD_STATUS.md`.

## Qualidade

`npm run build`, `npm run lint`, `npm test` e `npm run test:e2e` precisam passar. `static-checks/` falha se aparecer cor
literal fora de `styles/tokens.css`, contraste abaixo de AA ou `any` no código de produção. Os testes E2E rodam axe em 14
telas e estados, nas larguras 360, 768, 1024 e 1440 px.

## Páginas de busca e analytics

`frontend/guides/` gera, no build, páginas HTML sem JavaScript (`/pc-ate-4000-reais`, `/pc-com-xeon` e outras),
`sitemap.xml` e `robots.txt`, a partir de `guides.json`. Esse arquivo é capturado do motor por
`scripts/capture-guides.sh`; um teste falha se os preços divergirem do catálogo. As páginas não existem em `npm run dev`:
use `npm run build && npm run preview`.

`src/lib/analytics.ts` carrega o Umami só quando `VITE_ANALYTICS_SRC` e `VITE_ANALYTICS_WEBSITE_ID` estão definidas no build.
Eventos: `recomendacao` (faixa de orçamento) e `oferta` (loja e categoria).
