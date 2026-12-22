# Montaê

Site brasileiro que monta PCs dentro de um orçamento: <https://montae.onrender.com>. A pessoa informa o valor e recebe
montagens completas, com preço de loja em reais, ou escolhe as peças uma a uma e confere se funcionam juntas.

- **Backend:** Rust com axum, em `backend/`. Lê o catálogo de um arquivo JSON, sem banco de dados.
- **Frontend:** React 19, TypeScript e Vite, em `frontend/`.
- **Catálogo:** `data/catalog.json`, com 71 peças, 3 kits, 2 pares de memória e 77 preços da KaBuM!, da Amazon Brasil e da Terabyte, vistos entre 2026-12-20 e 2026-12-22.

`app/` e `tests/` guardam o antigo backend Python, só como referência. Ele **não abre o catálogo atual**: veja
[Backend Python](#backend-python).

## Rodar na sua máquina

Requisitos: Rust 1.88 ou superior e Node.js. Conferido com Rust 1.97.1 e Node 24.22.

```bash
make install    # dependências do backend e do frontend
make run        # backend e frontend juntos
```

Abra <http://localhost:5173>. O Vite encaminha `/api`, `/health` e `/r/` para o backend, na porta 8080.

| Comando | O que faz |
| --- | --- |
| `make run-b` | Só o backend, em <http://127.0.0.1:8080> |
| `make run-f` | Só o frontend, em <http://localhost:5173> |
| `make build` | Build do frontend em `frontend/dist` |
| `make build-b` | Binário otimizado em `backend/target/release/montador-backend` |
| `make run-b-release` | Gera e roda o binário otimizado |
| `make check-prices` | Lista preços vencidos, perto de vencer e sem estoque |

## Testar

```bash
make test       # testes do backend
make test-f     # testes do frontend
make lint       # rustfmt, clippy e oxlint
make test-e2e   # Playwright contra o backend Rust real
cd frontend && npm run typecheck
```

Antes do primeiro E2E, instale o navegador com `cd frontend && npx playwright install chromium`. O E2E usa as portas
18080, 18081, 14173 e 14174 e **reaproveita o servidor que já estiver nelas**. Confira se estão livres, ou o teste pode
rodar contra outra cópia do projeto.

O CI (`.github/workflows/ci.yml`) roda essas verificações em cada PR.

## Configurar o backend

| Variável | Padrão | Função |
| --- | --- | --- |
| `MONTADOR_CATALOG_PATH` | `data/catalog.json` | Arquivo do catálogo |
| `MONTADOR_HOST` | `127.0.0.1` | Endereço de escuta |
| `MONTADOR_PORT` | `8080` | Porta; vale mais que `PORT` |
| `PORT` | não definida | Porta definida pela hospedagem |
| `MONTADOR_CORS_ORIGINS` | vazia | Outras origens aceitas, separadas por vírgula |
| `MONTADOR_MAX_CONCURRENT_SEARCHES` | `4` | Buscas simultâneas; o excedente espera ou recebe 503 |
| `MONTADOR_PRICE_FRESH_DAYS` | `7` | Dias sem aviso no preço |
| `MONTADOR_PRICE_MAX_AGE_DAYS` | `30` | Dias até o preço vencer |
| `RUST_LOG` | `info` | Nível de log |

Se o arquivo do catálogo não existir, o servidor sobe e `/health` responde 503. Se o arquivo for inválido, ele não sobe.

## API

| Método | Caminho | Função |
| --- | --- | --- |
| GET | `/health` | Estado do catálogo e dos preços |
| GET | `/api/v1/catalog/components` | Peças e preços |
| POST | `/api/v1/mount/recommend` | Montagens para um orçamento, com peças fixadas opcionais |
| POST | `/api/v1/mount/check` | Confere as peças escolhidas |
| POST | `/api/v1/mount/options` | Diz quais peças de uma categoria combinam com as escolhidas |
| POST | `/api/v1/mount/compare` | Responde `501`: ainda não existe |

Com o backend no ar, a documentação interativa fica em <http://127.0.0.1:8080/docs>. O contrato completo está em
`docs/API_CONTRACT.md`.

## O que o motor garante

- Uma montagem só é recomendada com compatibilidade confirmada nas regras abaixo, fonte adequada, preço válido, estoque
  e total dentro do orçamento. As demais aparecem com ressalva e o motivo.
- **Exceção:** no modo Econômico, um kit (peças vendidas num anúncio só) pode ser recomendado com um dado por confirmar, sempre
  com o risco escrito antes do total e nunca como confirmado. O modo Seguro não mostra esses kits.
- Dinheiro é sempre centavo inteiro. Preço ausente nunca vira zero.
- Preço com mais de 7 dias ganha aviso. Com mais de 30, a peça deixa de ser recomendada.
- O motor confere soquete, a lista de processadores da placa-mãe (com a BIOS mínima), altura do cooler no gabinete, tipo
  de memória, soquete e capacidade do cooler, formato da placa-mãe no gabinete e
  interface e comprimento da placa de vídeo.
- O cooler que vem na caixa do processador conta quando o anúncio diz que ele vem junto; o total não soma outro.
- A potência da fonte é uma **estimativa** com 30% de folga, não uma medição.

Em 2026-12-22, o PC mais barato custava R$ 845,86 com o kit de Core i5-3470 (com risco avisado) e R$ 1.695,70 sem kit: Ryzen 3
3200G com vídeo integrado, 8 GB de RAM e SSD de 120 GB.

## O que ele ainda não confere

- **Tamanho da fonte** no gabinete (B18). O comprimento da placa de vídeo é conferido quando a loja publica a medida;
  sem ela, o PC aparece com um aviso.
- **Placas X99:** nenhuma tem lista de processadores com fonte, então aparecem como não confirmadas e ficam fora das
  recomendações (B19). A exceção é a Jieshu X99, vendida em kit com o Xeon E5-2680 v4.
- Canais de memória, altura da memória e tipo de conexão do SSD.

A lista completa, com provas, está em `docs/BACKLOG.md` e `docs/process/AUDITORIA_2026-12-22.md`.

## Atualizar o catálogo

O catálogo é atualizado à mão, no formato `format_version: 2`. O carregador recusa chave desconhecida, ID repetido e
data sem fuso. Siga `docs/process/ATUALIZACAO_PRECOS.md` para preços e `docs/process/OFERTAS.md` para ofertas novas.
Especificação sem fonte fica de fora, e dado contraditório vai para `spec_conflicts`.

## Backend Python

O Python só lê o catálogo no formato 1, e o atual está no formato 2 desde 2026-12-21. Conferido em 2026-12-22, depois de
`make install-py`:

- `make rollback` e `make compare` param com `unsupported catalog format_version 2`;
- `make test-py` tem 187 testes que passam e 6 que falham, todos no catálogo real.

**Hoje não há rollback para o Python** (B16).

## Onde fica cada coisa

```text
backend/src/          servidor HTTP, configuração e verificação de preços
backend/crates/core/  catálogo, regras de compatibilidade e motor de montagem
frontend/src/         telas, componentes e cliente da API
frontend/e2e/         testes no navegador
frontend/guides/      guias gerados no build
data/                 catálogo ativo, peças arquivadas e buscas de ofertas
tools/                conferência de preços, links de afiliado, importação de ofertas e comparação dos backends
docs/                 contrato, design, processos e implantação
```

- Publicar: `docs/DEPLOY_RENDER.md`, `docs/DEPLOY_ESTATICO.md` e `docs/DEPLOY_DOCKER.md`
- Nota de desempenho das peças: `docs/DESEMPENHO.md`
- Regras para contribuir: `AGENTS.md`
