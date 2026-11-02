# Migração Python → Rust

Backend em `backend/` (Rust, axum). **O backend Python em `app/` está congelado desde M1
(02/11/2026)** no estado do commit `a59bd82`. Ele fica como referência histórica, não recebe as regras novas e deixou
de ser caminho de reversão e portão de comparação (seção "Python congelado").

## Evidências de equivalência

Medido em 2026-10-31, com Python 3.14.8 e FastAPI 0.162 contra Rust 1.97.1 e axum 0.8.9.

| Verificação | Resultado |
| --- | --- |
| `tools/compare_backends.py` (status, headers, bytes do corpo) | 0 divergências em 6.217 casos; 3 desvios conhecidos (item 1 abaixo) |
| Cenários comparados | 22 catálogos: real, misto, vazio, ausente, USD, BRL, sem fonte, incompatível e 14 de defeito único |
| Fuzz de JSON com semente fixa | 5.000 corpos mutados, incluídos nos casos acima |
| `cargo test` | 195 passaram, incluindo 887 respostas de validação capturadas do Python e 198 valores de semântica da stdlib |
| `pytest` (Python intacto) | 193 passaram |
| Frontend em Chromium, nos dois backends | Texto de `/montar-manual` e `/montar-orcamento` (R$ 3.000 e R$ 1.000) idêntico; nenhum erro de console |
| Binário com `env -i` | Sobe e responde; SIGTERM encerra com código 0; catálogo inválido sai com código 1 |

Nenhum dado de produção foi usado. Não existe auditoria de dependências registrada: `cargo-audit`
não está instalado neste ambiente e não foi instalado por esta migração.

## Desvios conhecidos

Cada item é um caso em que o Rust difere do Python de propósito ou por limitação.

1. **Surrogato isolado em JSON** (`"\ud800"`): `String` não o representa, então vira U+FFFD. O Python
   respondia 500 ao ecoar o valor em um erro de validação; o Rust responde o 422 esperado. Bytes
   UTF-8 de surrogato (`ED A0 80`) e UTF-16/32 com surrogato isolado viram `400 BAD_REQUEST`.
2. **Limite de corpo (novo)**: acima de 1 MiB, `413 PAYLOAD_TOO_LARGE`. O Python não tinha limite.
3. **Prazo de leitura do corpo (novo)**: 30 s, depois `408 HTTP_408`. O Python não tinha prazo.
4. **Aninhamento de JSON**: acima de 1.000 níveis, `400 BAD_REQUEST`. No Python o limite depende da
   pilha: 20.000 níveis ainda respondiam 422 e 100.000 respondiam 400.
5. **Inteiros acima de `u64` no catálogo**: `price_cents` maior rejeita o arquivo no startup. Em
   `specs`, o valor é tratado como não interpretável e o dado fica desconhecido.
6. **Dígitos não ASCII em `specs`** (`"٣٠٠"`): o `int()` do Python os aceitava; aqui o dado fica
   desconhecido. Nenhum valor do catálogo atual é afetado.
7. **Token de socket com marcas combinantes**: `char::is_alphanumeric` e `str.isalnum` diferem nesses
   caracteres. Afeta só tokens não ASCII, que o catálogo atual não tem.
8. **Validação de URL do catálogo**: a verificação NFKC de `netloc` do `urlsplit` não foi portada.
9. **Data no limite do calendário**: um preço de `0001-01-01` com offset positivo causava
   `OverflowError` (500) ao avaliar a freshness no Python; aqui é apenas um preço vencido.
10. **Header `server: uvicorn`**: não é enviado.
11. **`--reload`**: `cargo run` não recarrega sozinho.
12. **Continuidade operacional (fase zero do `docs/ROADMAP.md`)**: mudanças feitas só no Rust, que é o backend em produção.
    `/health` traz o estado do catálogo e dos preços e responde 503 sem catálogo; `POST /mount/recommend` manda para revisão
    ofertas indisponíveis ou sem estoque registrado e acrescenta `unavailable_component_ids` e
    `availability_unknown_component_ids`; pode responder `503 SERVICE_BUSY`; preço zero impede a carga do catálogo; data de
    observação futura conta como vencida. `tools/compare_backends.py` classifica esses casos e usa estoque disponível nos
    catálogos comparados. O frontend aceita a ausência dos campos novos, então o rollback continua funcionando, mas sem
    essas proteções.

Não migrados por não terem uso fora de testes: `PriceSnapshot` e `score_by_price`. Este último vinha
depois do total na chave de ordenação e, sendo função só do total, nunca desempatava nada.

## Desempenho

Ambiente: Xeon E3-1275 (8 threads), 15 GB, mesma máquina. Binário de release. Cliente Python
sequencial ou com threads, compartilhado entre os dois lados, com o catálogo real (161 componentes,
50.000 combinações). Reproduza com `make bench`.

| Carga | Python p50 / p95 / p99 (ms) | Rust p50 / p95 / p99 (ms) | Python req/s | Rust req/s |
| --- | --- | --- | --- | --- |
| `GET /health` | 1,00 / 1,21 / 1,41 | 0,22 / 0,29 / 0,36 | 965 | 4.336 |
| `GET /health`, 16 conexões | 12,6 / 15,2 / 16,6 | 3,6 / 6,2 / 7,5 | 1.261 | 4.272 |
| `GET /catalog/components` | 4,37 / 5,19 / 6,35 | 0,51 / 0,67 / 0,71 | 224 | 1.872 |
| `POST /recommend` | 8.533 / 8.598 / 8.598 | 324 / 576 / 720 | 0,12 | 2,73 |
| `POST /recommend`, 4 conexões | 34.288 / 38.390 / 38.390 | 691 / 918 / 1.222 | 0,11 | 5,63 |

| Recurso | Python | Rust |
| --- | --- | --- |
| Startup até `/health` | 567 ms | 6 ms |
| RSS após o startup | 54,5 MB | 5,1 MB |
| Pico de RSS, ao fim da carga | 485,6 MB | 460,1 MB |

Limitações da medição: o cliente Python limita o throughput de `/health` no lado Rust, então esse
número é um piso. As amostras de `recommend` foram 10 e 8 no Python contra 100 no Rust, por causa do
tempo de execução; os percentis altos do Python equivalem praticamente ao máximo. O pico de memória é
parecido porque cada requisição materializa até 50.000 montagens; no Rust, ele ocorre com 4 requisições
simultâneas. Nada foi otimizado além da tradução direta.

## Substituir o backend

1. `make build-b` e o CI verde (`make compare` deixou de ser condição: o Python está congelado).
2. Copie `backend/target/release/montador-backend` e `data/catalog.json` para o destino.
3. Configure `MONTADOR_CATALOG_PATH`. Sem ela, o binário procura o caminho da árvore em que foi
   compilado.
4. Compile na arquitetura de destino: o `~/.cargo/config.toml` deste ambiente usa
   `target-cpu=native`, então o binário pode não rodar em outra CPU. Para um binário portável:
   `RUSTFLAGS="-C strip=symbols" cargo build --release --manifest-path backend/Cargo.toml`.
5. Aponte o serviço para o binário, no lugar de `uvicorn app.main:app`. O frontend não muda.

Variáveis: `MONTADOR_CATALOG_PATH`, `MONTADOR_HOST` (padrão `127.0.0.1`), `MONTADOR_PORT` (padrão
`8080`, com precedência sobre `PORT`), `PORT`, `MONTADOR_CORS_ORIGINS`, `RUST_LOG` (padrão `info`). Não há
segredos. Implantação no Render: `docs/DEPLOY_RENDER.md`.

## Python congelado

Decisão do plano M1, aprovado em 02/11/2026. O Python não tem as regras de estoque, validade de 7 dias, origem das
ofertas nem a busca em duas passagens. Por isso:

- **Reverter = voltar ao deploy anterior no Render**, não ao Python (`docs/DEPLOY_RENDER.md`);
- `make compare`, `make bench`, `make fixtures` e `make test-py` continuam disponíveis para consulta, mas não são
  portão de nada. Divergências novas são esperadas;
- `tests/test_real_catalog.py` falha desde a Fase Zero, porque exige estoque em todos os preços, e não será corrigido;
- o CI não roda o Python.

Remover `app/`, `tests/`, `pyproject.toml` e os alvos `*-py`, `compare`, `bench` e `fixtures` do `Makefile` exige
decisão própria. As fixtures em `backend/tests/fixtures/` continuam protegendo o contrato sem o Python.


## Manter o OpenAPI

`backend/assets/` contém o OpenAPI e as páginas de documentação capturados do FastAPI e servidos
byte a byte. Uma mudança de contrato no Rust precisa atualizar `backend/assets/openapi.json` à mão.
