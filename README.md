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

## Catálogo local

O catálogo real fica em `data/catalog.json` e é carregado no startup. Ele é um
snapshot versionável, não um banco de dados e não é atualizado automaticamente.

O snapshot atual contém **18 componentes e 18 preços**, observados em
**2026-10-25T16:47–16:48Z**:

- 1 processador
- 4 placas-mãe
- 5 módulos de memória
- 4 SSDs
- 4 fontes

Todos os preços são do mercado brasileiro, em BRL, e foram registrados a partir
de páginas de produto do marketplace KaBuM!. O preço regular exibido é o valor
usado no total; o valor à vista/PIX e o vendedor do marketplace ficam na nota do
registro de preço. Não há links de afiliado inventados. A disponibilidade
registrada é a observada no momento da coleta.

O caminho pode ser substituído por variável de ambiente:

```bash
MONTADOR_CATALOG_PATH=/caminho/para/catalog.json \
  uvicorn app.main:app --host 127.0.0.1 --port 8080
```

Comportamento de carregamento:

- arquivo ausente: a aplicação inicia com `catalog.state = "unavailable"` e uma
  explicação; o endpoint de catálogo não falha;
- arquivo vazio válido: `catalog.state = "empty"`;
- arquivo existente mas inválido: o startup falha com `CatalogLoadError`, em vez
  de substituir dados corrompidos por dados vazios.

### Formato do arquivo

O formato atual é o `format_version: 1`. O carregador é estrito: chaves
desconhecidas, IDs duplicados, preços órfãos, valores monetários fracionários e
datas sem timezone são rejeitados.

```json
{
  "format_version": 1,
  "updated_at": "2026-10-25T16:48:13Z",
  "components": [
    {
      "id": "cpu-exemplo",
      "component_type": "cpu",
      "name": "Processador de exemplo",
      "brand": "Fabricante",
      "platform": "intel_xeon_lga2011_3",
      "socket": "LGA2011-3",
      "specs": { "tdp_watts": "105" },
      "notes": "Informação conforme a página do produto."
    }
  ],
  "prices": [
    {
      "component_id": "cpu-exemplo",
      "store": "Loja",
      "price_cents": 69999,
      "currency": "BRL",
      "url": "https://loja.example/produto",
      "in_stock": true,
      "observed_at": "2026-10-25T16:47:22Z",
      "source": "página do produto",
      "note": "Preço regular; valor à vista/PIX: R$ 594,99."
    }
  ]
}
```

Regras para adicionar ou atualizar dados:

- use `price_cents` inteiro, nunca float;
- use a URL exata do anúncio, não uma página de busca;
- registre `observed_at` com timezone e `source` verificável;
- omita uma especificação quando ela não estiver documentada; não preencha por
  suposição;
- para ECC registrada, use `ecc_type: "registered"` no módulo e só marque
  `ecc_support` na placa quando o suporte estiver explícito;
- para consumo, use `power_draw_watts`, `tdp_watts` ou `consumption_watts`;
- atualize `updated_at` após uma coleta e execute os testes.

O carregador valida `format_version`, datas, URLs, moedas, inteiros, IDs e
referências. O teste do catálogo real também confere contagens e a presença de
todos os preços.

### Freshness e preços desatualizados

O motor compara a data de observação do preço com o **tempo atual**, não com o
`updated_at` do arquivo. O catálogo usa uma janela padrão de 30 dias. Preços
mais antigos continuam visíveis em `review_candidates` com o motivo
`stale_price`, mas não entram em `configs` como recomendação.

Se o arquivo for antigo, a aplicação continua funcionando e explica que os
preços precisam ser revisados; ela não transforma preço antigo em preço atual.

## Testes e verificação estática

```bash
python -m pytest
ruff check .
ruff format --check .
```

Os testes HTTP usam o `TestClient` do FastAPI. A suíte cobre domínio,
compatibilidade, carregamento estrito do catálogo, estados financeiros,
geração, ranking, endpoints e o catálogo real embarcado.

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
| GET | `/api/v1/catalog/components` | Implementado; catálogo real carregado de `data/catalog.json` |
| POST | `/api/v1/mount/recommend` | Implementado |
| POST | `/api/v1/mount/compare` | `501 NOT_IMPLEMENTED` (sem persistência) |

O contrato detalhado está em `docs/API_CONTRACT.md`.

## Estrutura

```text
app/
    main.py                 # aplicação ASGI e caminho do catálogo
    api/                    # rotas, schemas Pydantic, tratamento de erros
    domain/                 # modelos e value objects independentes de HTTP
    catalog/                # catálogo em memória e carregador JSON estrito
    compatibility/          # regras de CPU/MB, RAM/ECC e PSU
    mounting/               # geração, estados financeiros e ranking
data/
    catalog.json            # snapshot real, versionável
tests/
    unit/                   # domínio, compatibilidade, loader, motor e ranking
    integration/            # endpoints HTTP e catálogo real
docs/
    API_CONTRACT.md
    MIGRATION.md
```

## Regras financeiras

- Dinheiro é representado por `Money` em **centavos inteiros** com moeda
  explícita. Não há ponto flutuante como representação monetária.
- Preço ausente não vira zero; o custo total fica **indeterminado**.
- `known_subtotal_cents` mostra a soma apenas dos componentes com preço na moeda
  solicitada; ele não é apresentado como total.
- Preços em moedas diferentes não são somados nem convertidos.
- O orçamento é inclusivo: `total == budget` está dentro do orçamento.
- Uma montagem com custo indeterminado nunca é declarada dentro do orçamento.
- O ranking nunca trata preço desconhecido como o menor preço.
- Uma configuração com preço desatualizado não é recomendada.

Estados financeiros: `within_budget`, `over_budget` e `indeterminate`.

## Compatibilidade e limitações atuais

- CPU × motherboard: socket exato quando ambos existem; plataforma como
  fallback quando ambas são conhecidas; caso contrário, `unknown`.
- RAM × motherboard: tipo de memória; slots quando a motherboard informa
  `ram_slots`/`memory_slots`; ECC registrada só é confirmada quando a placa
  documenta suporte explícito. Sem esse dado, a compatibilidade é `unknown`.
- PSU: o consumo conhecido é somado; se já exceder a potência nominal, a
  montagem é rejeitada mesmo com dados faltando. Sem dados de consumo de todos
  os componentes selecionados, a adequação da PSU permanece `unknown`.
- GPU, cooler e gabinete opcionais: o motor escolhe sempre o primeiro
  candidato de cada categoria. Não há checagem de PCIe, dimensões, socket de
  cooler ou form factor.
- **Não há recomendação confirmada no snapshot atual** porque as descrições
  verificadas das placas-mãe, memórias e SSDs não informam consumo. As 320
  combinações geradas aparecem como `review_candidates`, principalmente com
  `compatibility_unknown` de PSU. Isso é intencional: o motor não inventa TDP.
- Só há um processador Xeon verificado no snapshot. Outras lojas bloquearam
  coleta automatizada ou não expunham preço estático; a limitação está
  registrada em vez de ser preenchida com anúncios inventados.
- O catálogo não tem endpoint de preços individuais nesta etapa; os registros
  completos, incluindo URL e nota, estão em `data/catalog.json`.
- Não há persistência, paginação, integração com lojas, scraping contínuo,
  afiliados automáticos ou frontend.
- `must_use_existing` é aceito no contrato, mas ainda não é suportado; valores
  não vazios retornam `422 UNSUPPORTED_OPTION`.
- `POST /api/v1/mount/compare` continua retornando `501 NOT_IMPLEMENTED`
  porque não existe armazenamento de configurações nesta etapa.
- Testes verdes não significam prontidão comercial; o catálogo é um snapshot
  manual e os dados de consumo/preço precisam ser revisados antes de uso real.
