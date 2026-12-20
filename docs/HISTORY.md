# Histórico do Montaê

Resumo das migrações e reconstruções. O detalhe completo está no histórico do Git.

## Zig → Python (antes de 2026-10)

O primeiro backend, em Zig, tinha catálogo sempre vazio, `recommend` respondendo `501`, preço ausente
contado como zero e consumo de fonte inventado (200 W/350 W). A reescrita em Python/FastAPI fixou as
regras que continuam valendo:

- dinheiro em centavos inteiros com moeda explícita; preço ausente deixa o total indeterminado;
- moedas diferentes não são somadas nem convertidas; orçamento zero é aplicado;
- compatibilidade desconhecida nunca vira confirmada; incompatibilidade comprovada é rejeitada;
- adequação da fonte pela metodologia `psu-v1` (valores publicados, allowances e margem de 30%);
- `200` com `review_candidates` quando há montagens mas nenhuma é recomendável; `422 NO_CONFIG_MATCH`
  só quando nada pôde ser gerado;
- montagem completa obrigatória (cooler, gabinete e, sem iGPU comprovada, GPU discreta);
- catálogo estrito: arquivo ausente inicia `unavailable`, arquivo corrompido impede o startup.

## Python → Rust (2026-10-31)

O backend foi reimplementado em Rust/axum (`backend/`) com equivalência demonstrada byte a byte:

| Verificação | Resultado |
| --- | --- |
| Comparação diferencial (status, headers, corpo) | 0 divergências em 6.217 casos, 22 catálogos, 5.000 corpos de fuzz |
| `cargo test` | 195 testes, incluindo 887 respostas de validação capturadas do Python |
| Desempenho de `POST /recommend` | p50 de 8.533 ms no Python contra 324 ms no Rust |
| Startup e memória | 567 ms e 54,5 MB no Python; 6 ms e 5,1 MB no Rust |

Desvios conscientes em relação ao Python, que continuam valendo:

1. Surrogato isolado em JSON vira U+FFFD (o Python respondia 500); bytes UTF-8 de surrogato viram `400`.
2. Corpo acima de 1 MiB: `413 PAYLOAD_TOO_LARGE`. Corpo não recebido em 30 s: `408`.
3. JSON com mais de 1.000 níveis de aninhamento: `400 BAD_REQUEST`.
4. `price_cents` acima de `u64` rejeita o catálogo; inteiro grande em `specs` fica desconhecido.
5. Dígitos não ASCII em `specs` e tokens de socket com marcas combinantes ficam desconhecidos.
6. A verificação NFKC de `netloc` das URLs do catálogo não foi portada.

As fixtures em `backend/tests/fixtures/` foram capturadas do Python real. Desde a remoção do Python
elas são dados estáticos: não podem mais ser regeneradas e só mudam quando o contrato muda de
propósito, com a mudança registrada no commit.

## Reconstrução do frontend (2026-10-31)

React 19 + Vite + React Router, com a bancada de montagem como elemento central, identidade escura com
cobre e tokens em `frontend/src/styles/tokens.css`. Na entrega: 252 testes unitários, 92 E2E contra o
backend real (axe WCAG 2.2 AA em 360, 768, 1024 e 1440 px) e Lighthouse entre 96 e 100 em performance
e 100 em acessibilidade. As fotos comerciais sem licença foram retiradas do build (B6 em `BACKLOG.md`).

## Remoção do Python (2026-12-20)

`app/`, a suíte `tests/` em Python, `pyproject.toml`, `tools/compare_backends.py` e os alvos do
`Makefile` que dependiam deles foram removidos. Os documentos de status da migração e da reconstrução
foram condensados neste arquivo.
