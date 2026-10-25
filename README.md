# Montador PC (backend)

Backend em Python para montagem e recomendação de PCs, com FastAPI.

A implementação anterior em Zig 0.17.0 foi removida. Python é a única linguagem
de implementação do backend. Consulte `docs/MIGRATION.md` para o histórico e
para as mudanças de comportamento da migração.

## Requisitos

- Python 3.12 ou superior (validado com Python 3.14.8)
- `pip`

## Instalação

```bash
python3 -m venv .venv
source .venv/bin/activate
python -m pip install --upgrade pip
python -m pip install -e ".[dev]"
```

As dependências de execução e desenvolvimento estão fixadas em
`pyproject.toml`.

## Testes e verificação estática

```bash
python -m pytest
ruff check .
ruff format --check .
```

Os testes HTTP usam o `TestClient` do FastAPI, que por sua vez usa `httpx2`.
Não é necessário iniciar um processo externo para testar os endpoints.

## Executar a API

```bash
source .venv/bin/activate
uvicorn app.main:app --host 127.0.0.1 --port 8080
```

- Documentação interativa: <http://127.0.0.1:8080/docs>
- OpenAPI: <http://127.0.0.1:8080/openapi.json>
- Health check: <http://127.0.0.1:8080/health>

## Endpoints

| Método | Path | Situação |
| --- | --- | --- |
| GET | `/health` | Implementado |
| GET | `/api/v1/catalog/components` | Implementado (catálogo vazio por padrão) |
| POST | `/api/v1/mount/recommend` | Implementado |
| POST | `/api/v1/mount/compare` | `501 NOT_IMPLEMENTED` (sem persistência) |

O contrato detalhado está em `docs/API_CONTRACT.md`.

## Estrutura

```text
app/
    main.py                 # aplicação ASGI para o Uvicorn
    api/                    # rotas, schemas Pydantic, tratamento de erros
    domain/                 # modelos e value objects independentes de HTTP
    catalog/                # catálogo em memória, independente de HTTP
    compatibility/          # regras de CPU/MB, RAM e PSU
    mounting/               # geração, estados financeiros e ranking
tests/
    unit/                   # domínio, compatibilidade, motor e ranking
    integration/            # endpoints HTTP com TestClient
docs/
    API_CONTRACT.md
    MIGRATION.md
```

## Regras financeiras

- Dinheiro é representado por `Money` em **centavos inteiros** com moeda
  explícita. Não há ponto flutuante como representação monetária.
- Preço ausente não vira zero; o custo total fica **indeterminado**.
- Preços em moedas diferentes não são somados nem convertidos.
- O orçamento é inclusivo: `total == budget` está dentro do orçamento.
- Uma montagem com custo indeterminado nunca é declarada dentro do orçamento.
- O ranking nunca trata preço desconhecido como o menor preço.

## Compatibilidade e limitações atuais

- CPU × motherboard: socket exato quando ambos existem; plataforma como
  fallback quando ambas são conhecidas; caso contrário, `unknown`.
- RAM × motherboard: tipo de memória quando ambos existem e slots quando a
  motherboard informa `ram_slots`/`memory_slots`; caso contrário, `unknown`.
- PSU: potência só é comparada quando **todos** os componentes selecionados
  (exceto a própria PSU) declaram consumo explícito em
  `power_draw_watts`, `tdp_watts` ou `consumption_watts`. Sem esses dados, a
  adequação da PSU é `unknown`.
- GPU, cooler e gabinete opcionais: o motor escolhe sempre o primeiro
  candidato de cada categoria. Não há checagem de PCIe, dimensões, socket de
  cooler ou form factor.
- O catálogo padrão é vazio. Não há dados fictícios embutidos.
- Os endpoints não implementam persistência, paginação, integração com lojas,
  afiliados ou frontend.
- `must_use_existing` é aceito no contrato, mas ainda não é suportado; valores
  não vazios retornam `422 UNSUPPORTED_OPTION`.
- `POST /api/v1/mount/compare` continua retornando `501 NOT_IMPLEMENTED`
  porque não existe armazenamento de configurações nesta etapa.
