# Contrato da API

Base local: `http://127.0.0.1:8080`

O contrato usa JSON UTF-8. Valores desconhecidos são representados por `null`
ou omitidos quando o campo é opcional; eles nunca são convertidos em uma
confirmação inventada.

## Endpoints

| Método | Path | Situação |
| --- | --- | --- |
| GET | `/health` | Implementado |
| GET | `/api/v1/catalog/components` | Implementado; lê o catálogo local |
| POST | `/api/v1/mount/recommend` | Implementado |
| POST | `/api/v1/mount/compare` | `501 NOT_IMPLEMENTED` |

## GET /health

Response `200`:

```json
{ "status": "ok" }
```

## GET /api/v1/catalog/components

Response `200`:

```json
{
  "components": [
    {
      "id": "cpu-exemplo",
      "component_type": "cpu",
      "name": "Processador de exemplo",
      "brand": "Fabricante",
      "platform": "intel_xeon_lga2011_3",
      "socket": "LGA2011-3",
      "specs": { "tdp_watts": "105" },
      "notes": null
    }
  ],
  "catalog": {
    "state": "loaded",
    "format_version": 1,
    "updated_at": "2026-10-25T16:48:13Z",
    "component_count": 1,
    "price_count": 1,
    "max_price_age_days": 30,
    "explanation": null
  },
  "explanation": null
}
```

Valores de `component_type`: `cpu`, `motherboard`, `ram`, `storage`, `gpu`,
`psu`, `cooler`, `case`, `other`.

Valores de `platform`: `amd_am4`, `amd_am5`, `intel_lga1700`,
`intel_lga1851`, `intel_x99`, `intel_xeon_lga2011_3`, `unknown`.

Estados de `catalog.state`:

- `loaded`: arquivo válido com pelo menos um componente;
- `empty`: arquivo válido sem componentes nem preços;
- `unavailable`: arquivo esperado não foi encontrado; a aplicação inicia e
  explica a ausência.

`catalog.explanation` e `explanation` explicam estados vazios/indisponíveis.
Arquivo existente mas inválido não vira catálogo vazio: o startup falha com
`CatalogLoadError`.

O endpoint não expõe os registros individuais de preço nesta etapa. Os preços,
URLs exatas, disponibilidade, vendedor e `observed_at` ficam em
`data/catalog.json`. O endpoint não tem paginação.

O snapshot embarcado possui 18 componentes e 18 preços. O teste de integração
confere essas contagens e a integridade referencial.

## POST /api/v1/mount/recommend

Request:

```json
{
  "budget_cents": 300000,
  "currency": "BRL",
  "must_use_existing": [],
  "prefer_lower_price": true
}
```

Campos:

- `budget_cents` (obrigatório): inteiro `>= 0`, em centavos.
- `currency` (opcional): `BRL` (padrão), `USD` ou `EUR`. Não há conversão.
- `must_use_existing` (opcional): lista de IDs. Ainda não suportado; lista não
  vazia retorna `422 UNSUPPORTED_OPTION`.
- `prefer_lower_price` (opcional): booleano, padrão `true`. Preservado para a
  ordenação/score; não altera os critérios de elegibilidade.
- Campos desconhecidos são rejeitados com `422 VALIDATION_ERROR`.

### Critérios de resposta

Uma configuração entra em `configs` somente quando **todos** os critérios
abaixo são verdadeiros:

- `compatibility == "confirmed"`;
- `financial_status == "within_budget"`;
- `total_price_cents` conhecido;
- nenhum preço ausente na moeda solicitada;
- nenhum preço desatualizado.

Quando existem configurações geradas mas nenhuma é recomendável, a resposta é
**`200`** com:

- `configs: []`;
- `review_candidates` preenchido;
- `explanation` textual.

O status **`422 NO_CONFIG_MATCH`** é reservado para quando **nenhuma**
configuração pôde ser gerada (catálogo vazio/indisponível, componente
obrigatório ausente ou todas as combinações incompatíveis). O `details` desse
erro informa o estado do catálogo e as contagens do motor.

### Response 200

Exemplo de configuração recomendada:

```json
{
  "configs": [
    {
      "id": "cpu1|mb1|ram1|st1|psu1",
      "cpu": { "...": "Component" },
      "motherboard": { "...": "Component" },
      "ram": [{ "...": "Component" }],
      "storage": [{ "...": "Component" }],
      "gpu": null,
      "psu": { "...": "Component" },
      "cooler": null,
      "case": null,
      "compatibility": "confirmed",
      "compatibility_notes": [],
      "compatibility_checks": [
        {
          "rule": "cpu_motherboard",
          "status": "confirmed",
          "reason": "socket match",
          "code": "socket_match"
        }
      ],
      "financial_status": "within_budget",
      "total_price_cents": 255000,
      "known_subtotal_cents": 255000,
      "currency": "BRL",
      "missing_price_component_ids": [],
      "stale_price_component_ids": [],
      "power_missing_component_ids": []
    }
  ],
  "review_candidates": [],
  "explanation": null
}
```

Exemplo de resposta `200` sem recomendação (pode ocorrer com o catálogo real):

```json
{
  "configs": [],
  "review_candidates": [
    {
      "id": "cpu1|mb1|ram1|st1|psu1",
      "compatibility": "unknown",
      "compatibility_checks": [
        {
          "rule": "psu",
          "status": "unknown",
          "reason": "insufficient data for power draw estimate",
          "code": "missing_power_data"
        }
      ],
      "financial_status": "within_budget",
      "total_price_cents": 184938,
      "known_subtotal_cents": 184938,
      "currency": "BRL",
      "missing_price_component_ids": [],
      "stale_price_component_ids": [],
      "power_missing_component_ids": ["mb1", "ram1", "st1"],
      "review_reasons": [
        {
          "code": "compatibility_unknown",
          "message": "Dados de consumo ausentes para: mb1, ram1, st1; a potência da fonte não pode ser confirmada.",
          "rule": "psu",
          "component_ids": ["mb1", "ram1", "st1"]
        }
      ]
    }
  ],
  "explanation": "Nenhuma configuração atende simultaneamente a compatibilidade confirmada, preço atual e orçamento. ..."
}
```

`review_candidates` contém todas as configurações geradas que não entram em
`configs`, na mesma ordenação determinística. Cada item tem os mesmos campos de
uma configuração recomendada, mais `review_reasons`. A lista não é paginada
nesta etapa; com o snapshot atual podem existir centenas de candidatos.

### Campos financeiros

- `total_price_cents`: total conhecido, ou `null` quando falta preço.
- `known_subtotal_cents`: soma dos componentes que têm preço na moeda
  solicitada. Não é apresentado como total quando há preço ausente.
- `missing_price_component_ids`: componentes sem preço utilizável na moeda.
- `stale_price_component_ids`: componentes com preço mais antigo que a janela
  de freshness.
- `financial_status`:
  - `within_budget`: total conhecido e `total_price_cents <= budget_cents`;
  - `over_budget`: total conhecido e `total_price_cents > budget_cents`;
  - `indeterminate`: ao menos um preço ausente; o total não é parcial nem zero.

Preços em outra moeda não preenchem a moeda solicitada e não são convertidos.
O orçamento é inclusivo.

### Motivos em `review_reasons`

- `compatibility_unknown`: uma ou mais verificações estão `unknown`. `rule`
  identifica `cpu_motherboard`, `ram` ou `psu`; para PSU,
  `component_ids` lista os componentes cujo consumo falta.
- `over_budget`: total conhecido acima do orçamento.
- `cost_indeterminate`: falta preço na moeda; `component_ids` lista os
  componentes afetados.
- `stale_price`: preço fora da janela de freshness; `component_ids` lista os
  componentes.
- `not_recommended`: fallback genérico quando nenhum outro motivo se aplica.

`explanation` resume as contagens e o primeiro candidato na ordem determinística
quando `configs` está vazio. Se houver recomendações, `explanation` é `null`;
os candidatos excluídos, se houver, continuam em `review_candidates` com seus
motivos.

### Freshness

A freshness é medida contra o **tempo atual**, não contra `updated_at` do
catálogo. O padrão é 30 dias (`Catalog.max_price_age_days`). Um catálogo antigo
não faz preços antigos parecerem atuais. Preço desatualizado não entra em
`configs`, mas permanece visível em `review_candidates` com `stale_price`.

### Formato de `compatibility_checks`

Cada verificação tem:

```json
{
  "rule": "psu",
  "status": "unknown",
  "reason": "insufficient data for power draw estimate",
  "code": "missing_power_data"
}
```

`rule` é atualmente `cpu_motherboard`, `ram` ou `psu`. Os campos `reason` e
`code` são diagnósticos; não substituem o status.

## Regras de compatibilidade

- CPU × motherboard: compara socket quando ambos existem. Se não houver socket
  em ambos, usa plataforma somente quando as duas são conhecidas. Sem dados
  suficientes, retorna `unknown`.
- RAM × motherboard: compara `ram_type`/`memory_type` quando ambos existem
  (case-insensitive). Verifica `ram_slots`/`memory_slots` quando presentes.
  Para módulos `ecc_type: "registered"`/RDIMM, exige suporte explícito
  `ecc_support` na motherboard; sem esse dado, retorna `unknown`. Se a placa
  documentar que não suporta ECC registrada, retorna `incompatible`.
- PSU: soma `power_draw_watts`/`tdp_watts`/`consumption_watts` de todos os
  componentes selecionados, exceto a PSU. Se o consumo **conhecido** já exceder
  a potência nominal, a montagem é rejeitada mesmo com outros dados faltando.
  Se faltar consumo de qualquer componente, a adequação é `unknown`; não há
  estimativa inventada.
- GPU, cooler e gabinete opcionais: para manter o comportamento legado, o motor
  escolhe o primeiro candidato de cada categoria sem verificar PCIe, dimensões,
  socket de cooler ou form factor.
- `incompatible` nunca aparece em `configs` nem em `review_candidates`; gera uma
  rejeição interna.

## Erros de recommend

`422 NO_CONFIG_MATCH` para zero configurações geradas:

```json
{
  "error_code": "NO_CONFIG_MATCH",
  "message": "Não foi possível gerar nenhuma configuração com o catálogo atual.",
  "details": "catálogo=empty; componentes=0; explicação do catálogo: ...; configurações geradas=0; compatibilidade confirmada=0; compatibilidade desconhecida=0; dentro do orçamento=0; acima do orçamento=0; custo indeterminado=0; limite_atingido=false; rejeições: missing_required:cpu=1"
}
```

`422 VALIDATION_ERROR` para JSON inválido, campos ausentes, orçamento negativo,
moeda desconhecida, campos extras ou tipos incorretos.

`422 UNSUPPORTED_OPTION` para `must_use_existing` não vazio.

## POST /api/v1/mount/compare

Permanece não implementado nesta etapa. O corpo da requisição não é avaliado.

Response `501`:

```json
{
  "error_code": "NOT_IMPLEMENTED",
  "message": "Endpoint não implementado nesta etapa.",
  "details": "A comparação exige configurações armazenadas; não há persistência nesta etapa."
}
```

## Formato de erro

Todos os erros da API seguem:

```json
{
  "error_code": "string",
  "message": "string",
  "details": "string|null"
}
```

Códigos usados:

- `VALIDATION_ERROR`
- `NO_CONFIG_MATCH`
- `UNSUPPORTED_OPTION`
- `NOT_IMPLEMENTED`
- `NOT_FOUND`
- `METHOD_NOT_ALLOWED`
- `HTTP_<status>` para outros erros HTTP encaminhados pelo framework.

## Catálogo e dados

O formato do arquivo, o procedimento de atualização, as fontes verificadas e as
limitações do snapshot estão em `README.md` e em `data/catalog.json`. O arquivo
é validado no startup; preços são inteiros em centavos, com URL exata do
anúncio e `observed_at` com timezone. Não há atualização automática de preços,
scraping contínuo, banco de dados, afiliados automáticos ou promessa de
prontidão comercial.
