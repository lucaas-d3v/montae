# Montaê — Instruções do Projeto (OpenCode)

## Contexto
- Produto: Montaê (<https://montae.onrender.com>) — plataforma brasileira de montagem e recomendação de PCs.
- Backend: Rust/axum em `backend/`, sem banco de dados. Python existe só nas ferramentas de `tools/` (ofertas, preços e afiliados). Não alterar contratos sem justificativa.
- Contrato de API: `docs/API_CONTRACT.md` é a fonte da verdade. Não inventar campos/estados.
- Dados: catálogo real em `data/catalog.json` (snapshot versionável); preços BRL reais.

## Comandos
- Backend: `make run-b` | `make test` | `make lint` | `make check-prices`.
- Ferramentas de `tools/`: `make test-tools`.
- Frontend: `cd frontend && npm run dev` | `build` | `lint` | `preview` | `test` | `test:e2e`.
- Frontend pela raiz: `make run-f` | `make dev` | `make test-f` | `make test-e2e`.

## Design e UX
- Seguir `docs/design/DESIGN_BRIEF_MONTAE.md` (identidade/direção) e `docs/design/DESIGN_TOKENS.md` (tokens).
- Identidade escura com o laranja do logo; a montagem recomendada aparece numa folha de orçamento clara
  (tokens `--paper-*` e `--ink-*`). Paleta: bg `#0F1115`, surface `#171A21`, border `#2A2D34`, primary `#FF6A1F`, text `#F5F5F5`, secondary `#A7ADB8`, success `#35C979`.
- Não usar valores mágicos soltos; tokens em CSS custom properties, só em `frontend/src/styles/tokens.css`.
- A bancada de montagem é o elemento central da experiência. Sem wizard obrigatório e sem modais como estrutura.
- Fotos de produto só com autorização comprovada; até lá, SVGs por categoria (B6 em `docs/BACKLOG.md`).
- Seguir `docs/ux/UX_GUIDE_MONTAE.md`, `docs/a11y/ACCESSIBILITY_GUIDE.md`.

## Skills (carregar via tool `skill` quando aplicável)
- `montae-design`: skill canônica de design/direção/proceso do Montaê.
- `frontend-design`: skill de direção visual distintiva (fonte: Anthropic, adaptada).
- `web-design-guidelines`: skill de auditoria/review de UI (fonte: Vercel).

## Workflow frontend
1. Entender → 2. Planejar → 3. Projetar → 4. Implementar → 5. Validar → 6. Entregar (ver `docs/process/WORKFLOW_FRONTEND.md`).

## Qualidade
- WCAG 2.2 AA; responsivo (mobile→desktop→ultrawide); estados loading/error/empty/success.
- Não duplicar regras de negócio do backend no front-end; exibir estados da API.
- Compatibilidade desconhecida nunca aparece como confirmada; estimativa nunca aparece como evidência.
- Pendências que dependem do backend ficam em `docs/BACKLOG.md`; não simular recurso inexistente.
- Acessibilidade e performance desde o início; sem dependências desnecessárias.

## Validação
- Frontend: `npm run build`, `npm run lint`, `npm test`, `npm run test:e2e` (contra o backend Rust real).
- Backend: `make test` / `make lint`.
- Ferramentas: `make test-tools`.
