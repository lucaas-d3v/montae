# Montaê — Instruções do Projeto (OpenCode)

## Contexto
- Produto: Montaê (montae.site) — plataforma brasileira de montagem e recomendação de PCs.
- Requisitos: `docs/PRODUCT_SPEC.md` é a fonte oficial (C-13). As decisões do proprietário ficam na seção 5.1; as C-nn
  pendentes não se resolvem por conta própria. Fases e matriz de rastreabilidade: `docs/IMPLEMENTATION_PLAN.md`.
- Backend: Rust/axum em `backend/`, um Cargo workspace. A API fica na raiz; `crates/core` reúne domínio, catálogo e
  motor, sem HTTP nem banco; `crates/db` cuida do PostgreSQL (sqlx 0.9). Python/FastAPI em `app/` está congelado desde
  M1: é só referência histórica (`docs/MIGRATION_RUST.md`). Não alterar contratos sem justificativa.
- Contrato de API: `docs/API_CONTRACT.md` é a fonte da verdade. Não inventar campos/estados.
- Dados: catálogo real em `data/catalog.json` (snapshot versionável); preços BRL reais, de coleta manual
  (`"origin": "manual"`, exceção de C-02), válidos por 7 dias. Banco: com `DATABASE_URL`, a API lê o catálogo
  publicado do PostgreSQL (M3, só no branch); sem ela, o arquivo. Produção ainda serve o arquivo. Regras de oferta, loja
  e histórico ficam em `montae_core::lifecycle`; operação do banco em `docs/db/OPERACAO_BANCO.md`.

## Comandos
- Backend: `make run-b` | `make test` | `make lint` | `make check-prices`.
- Banco: `make db-up` | `make db-test` | `make db-import` | `make db-export` | `make db-drill` | `make db-probe` |
  `make db-check` | `make run-b-db` (API lendo o banco) | `make db-prepare` (atualiza `backend/.sqlx` depois de mudar
  consulta ou migração). Migração aplicada é imutável: mudança de esquema é migração nova, só de acréscimo.
- Worker de coleta (M4, `backend/crates/worker`): `make worker-run` | `make worker-serve` | `make worker-status`. Nenhuma
  fonte está autorizada: não registrar adaptador sem API ou feed oficial, termos e credencial (`docs/process/WORKER.md`,
  `docs/fontes/FONTES_E_AFILIADOS.md`). Adaptadores de teste ficam só nos testes.
- Imagem do Render: `tools/smoke-render-image.sh` (exige Docker).
- Frontend: `cd frontend && npm run dev` | `build` | `lint` | `preview` | `test` | `test:e2e`.
- Frontend pela raiz: `make run-f` | `make dev` | `make test-f` | `make test-e2e`.

## Design e UX
- Seguir `docs/design/DESIGN_BRIEF_MONTAE.md` (identidade/direção) e `docs/design/DESIGN_TOKENS.md` (tokens).
- Identidade escura com cobre. Paleta oficial obrigatória: bg `#0F1115`, surface `#171A21`, border `#2A2D34`,
  primary `#B87333`, text `#F5F5F5`, secondary `#A7ADB8`, success `#35C979`.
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
- Frontend: `npm run build`, `npm run lint`, `npm test`, `npm run test:e2e` (contra o backend Rust real, com relógio
  fixo no `updated_at` do catálogo).
- Backend: `make test`, `make lint` e, com o banco local, `make db-test`.
- CI: `.github/workflows/ci.yml` e `image.yml`. Nada é publicado sem aprovação do proprietário (`docs/DEPLOY_RENDER.md`).
- Custo: teto de R$ 50/mês para toda a infraestrutura (C-10); nenhum serviço pago sem autorização.
