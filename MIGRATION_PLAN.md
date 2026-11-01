# Plano de migração: backend Python → Rust

Status de execução: ver `MIGRATION_STATUS.md`. Relatório e desvios: `docs/MIGRATION_RUST.md`.

## 1. Arquitetura atual (auditada em 2026-10-31)

- Python 3.14, FastAPI 0.162, Pydantic 2.14, Starlette 1.10, Uvicorn 0.54 em `app/` (~2.900 linhas).
- **Sem** banco de dados, ORM, migrações, autenticação, sessões, cache, filas, tarefas em
  segundo plano, integrações externas ou métricas. Toda a persistência é um arquivo JSON
  lido uma única vez no startup (`data/catalog.json`).
- Configuração: só `MONTADOR_CATALOG_PATH`. Host/porta vêm da linha de comando do Uvicorn.
- Sem Dockerfile, CI ou arquivo de implantação no repositório; o `Makefile` é o único script.
- Frontend (`frontend/`): React/Vite, consome `/health`, `/api/v1/catalog/components` e
  `/api/v1/mount/recommend`, com `VITE_API_BASE` (padrão `http://127.0.0.1:8080`). Imagens
  `/img/...` são servidas pelo próprio frontend, não pelo backend.

| Camada | Python | Função |
| --- | --- | --- |
| Domínio | `app/domain/*` | Tipos e invariantes |
| Catálogo | `app/catalog/*` | Carga estrita do JSON, seleção de preço, freshness |
| Compatibilidade | `app/compatibility/*` | Regras de CPU/MB, RAM/ECC, cooler, gabinete, GPU, PSU (`psu-v1`) |
| Motor | `app/mounting/*` | Produto cartesiano com poda, limite de 50.000 combinações, ranking |
| HTTP | `app/api/*` | Rotas, schemas, erros, CORS |

## 2. Inventário de endpoints

| Método | Path | Comportamento |
| --- | --- | --- |
| GET | `/health` | `{"status":"ok"}` |
| GET | `/api/v1/catalog/components` | Catálogo completo, com preços; sem paginação |
| POST | `/api/v1/mount/recommend` | Motor; paginação independente por 4 query params |
| POST | `/api/v1/mount/compare` | Sempre `501 NOT_IMPLEMENTED`; não lê o corpo |
| GET, HEAD | `/openapi.json`, `/docs`, `/redoc`, `/docs/oauth2-redirect` | Documentação gerada pelo FastAPI |

Comportamentos implícitos do framework que também fazem parte do contrato observável:

- `details` de `VALIDATION_ERROR` é o `json.dumps` da lista de erros do Pydantic, incluindo
  mensagens do decoder JSON do CPython e posição do erro;
- `HEAD` nas rotas de API responde 405; barra final responde 307; path percent-decoded;
- `Vary: Origin` em toda resposta; CORS com 4 origens fixas e credenciais; preflight do Starlette;
- corpo sem `Content-Type` JSON não é interpretado como JSON (`strict_content_type`);
- query params aceitam `1.0`, `+2`, ` 2`, `1_0` e inteiros arbitrariamente grandes.

## 3. Dependências críticas

Nenhum serviço externo. As dependências críticas são semânticas: `json.loads`, `int()`,
`str.casefold/strip`, `datetime.fromisoformat`, `urlparse` e as mensagens do Pydantic.

## 4. Estratégia

Reimplementação direta em um crate novo (`backend/`), com o Python intacto ao lado até a
equivalência ser demonstrada. As duas versões são comparadas por uma ferramenta diferencial
que sobe os dois servidores com os mesmos catálogos. **A remoção do Python fica para decisão do
dono do repositório**: `app/` e `tests/` têm alterações não commitadas que seriam perdidas.

Stack: Tokio + axum 0.8 (somente HTTP/1, como o Uvicorn) + serde/serde_json + tower-http
(trace, catch-panic) + tracing + caseless. SQLx e Reqwest não entram: não há banco nem cliente HTTP.

## 5. Mapeamento de componentes

| Python | Rust |
| --- | --- |
| `app/main.py` | `src/main.rs`, `src/config.rs` |
| `app/domain/*` | `src/domain/*` |
| `app/catalog/catalog.py` | `src/catalog/mod.rs` |
| `app/catalog/loaders.py` | `src/catalog/loader.rs` |
| `app/compatibility/rules.py`, `power.py` | `src/compatibility/rules.rs`, `power.rs` |
| `app/mounting/*` | `src/mounting/{build,generator,ranking}.rs` |
| `app/api/factory.py` + roteamento Starlette | `src/api/app.rs` |
| CORSMiddleware | `src/api/cors.rs` |
| `app/api/routes/mount.py` | `src/api/recommend.rs` |
| `app/api/schemas/*` | `src/api/dto.rs` |
| Pydantic/FastAPI (validação) | `src/api/validation.rs` |
| `exception_handlers.py`, `errors.py` | `src/api/errors.rs` |
| OpenAPI/Swagger/ReDoc gerados | `backend/assets/*` (capturados do FastAPI, servidos byte a byte) |
| `json`, `int()`, `datetime`, `urllib`, `str` | `src/py/*` |

## 6. Riscos técnicos

| Risco | Mitigação |
| --- | --- |
| Divergência sutil de semântica Python | Implementação literal + testes contra valores capturados do Python |
| Mensagens do Pydantic/JSON mudarem | Fixture dourada e fuzz diferencial |
| OpenAPI estático desatualizar | Teste compara rotas; regenerar é um passo documentado |
| `panic = "abort"` no `~/.cargo/config.toml` derrubar o servidor | `backend/.cargo/config.toml` força `unwind`; catch-panic → 500 |
| `target-cpu=native` global gerar binário não portável | Documentado no procedimento de implantação |
| Preços vencerem em 2026-11-24 e testes apodrecerem | Testes do catálogo real injetam o instante de referência |

## 7. Testes de equivalência

1. Portar a suíte Python para testes Rust, com os mesmos cenários.
2. Fixture dourada `backend/tests/fixtures/` gerada a partir do Python real
   (validação HTTP e semântica de `int`, `fromisoformat`, `urlparse`, `casefold`).
3. `tools/compare_backends.py`: compara status, headers relevantes e **bytes do corpo** nos dois
   servidores, com catálogos real, vazio, ausente e sintético, além de fuzz com semente fixa.
4. Carga comparativa com a mesma ferramenta, nos dois servidores.

## 8. Critérios objetivos de conclusão

- [x] `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`
- [x] Suíte Python continua verde (referência intacta)
- [x] Comparação diferencial sem divergência não documentada
- [x] Frontend funcionando contra o binário Rust (build e fluxo real)
- [x] Binário sobe sem Python no runtime
- [x] Documentação, `Makefile`, rollback e procedimento de substituição atualizados
