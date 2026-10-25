# Contrato da API

Base local: `http://127.0.0.1:8080`

## Endpoints

| Método | Path | Situação |
| --- | --- | --- |
| GET | `/health` | Implementado |
| GET | `/api/v1/catalog/components` | Implementado |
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
{ "components": [] }
```

Quando houver componentes no catálogo em memória, cada item tem o formato:

```json
{
  "id": "cpu1",
  "component_type": "cpu",
  "name": "Processador de exemplo",
  "brand": "Fabricante",
  "platform": "amd_am5",
  "socket": "AM5",
  "specs": { "tdp_watts": "120" },
  "notes": null
}
```

Valores de `component_type`: `cpu`, `motherboard`, `ram`, `storage`, `gpu`,
`psu`, `cooler`, `case`, `other`.

Valores de `platform`: `amd_am4`, `amd_am5`, `intel_lga1700`,
`intel_lga1851`, `intel_x99`, `intel_xeon_lga2011_3`, `unknown`.

O catálogo padrão da aplicação é vazio. O endpoint não inventa dados e não
possui paginação nesta etapa.

## POST /api/v1/mount/recommend

Request:

```json
{
  "budget_cents": 150000,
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
- `prefer_lower_price` (opcional): booleano, padrão `true`. Preservado por
  compatibilidade com o contrato anterior.
- Campos desconhecidos são rejeitados com `422 VALIDATION_ERROR`.

Response `200`:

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
      "financial_status": "within_budget",
      "total_price_cents": 255000,
      "currency": "BRL"
    }
  ],
  "explanation": null
}
```

Somente configurações com `compatibility == "confirmed"` e
`financial_status == "within_budget"` são retornadas como recomendações. Se
nenhuma configuração atender a esses dois critérios, a resposta é `422
NO_CONFIG_MATCH`.

### Estados do motor

Compatibilidade (`compatibility`):

- `confirmed`: todas as verificações feitas tiveram dados suficientes e
  confirmaram compatibilidade.
- `unknown`: não houve evidência de incompatibilidade, mas faltam dados.
- `incompatible`: nunca aparece em `configs`; gera uma rejeição e a montagem
  não é emitida.

Estado financeiro (`financial_status`):

- `within_budget`: custo conhecido e `total_price_cents <= budget_cents`.
- `over_budget`: custo conhecido e `total_price_cents > budget_cents`.
- `indeterminate`: ao menos um componente não tem preço utilizável na moeda
  solicitada. O total não é parcial e não é zero.

O motor preserva internamente montagens `over_budget` e `indeterminate`, mas
elas não são retornadas como recomendações. O `details` do erro
`NO_CONFIG_MATCH` resume quantas configurações existem em cada estado.

### Erros de recommend

`422 NO_CONFIG_MATCH`:

```json
{
  "error_code": "NO_CONFIG_MATCH",
  "message": "Não foi possível montar uma configuração que atenda aos requisitos.",
  "details": "configurações geradas=1; compatibilidade confirmada=1; compatibilidade desconhecida=0; dentro do orçamento=0; acima do orçamento=1; custo indeterminado=0; limite_atingido=false; rejeições: nenhuma"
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

## Regras de compatibilidade

- CPU × motherboard: compara socket quando ambos existem. Se não houver socket
  em ambos, usa plataforma somente quando as duas são conhecidas. Sem dados
  suficientes, retorna `unknown`.
- RAM × motherboard: compara `ram_type`/`memory_type` quando ambos existem
  (case-insensitive). Verifica `ram_slots`/`memory_slots` quando presentes.
  Sem dados suficientes, retorna `unknown`.
- PSU: compara potência e consumo somente quando há dados explícitos. O motor
  não inventa consumo. A estimativa soma `power_draw_watts`/`tdp_watts`/
  `consumption_watts` de todos os componentes selecionados, exceto a PSU. Se
  qualquer componente selecionado não declarar consumo, a adequação da PSU é
  `unknown`.
- Ausência de informação nunca é convertida em compatibilidade confirmada.

## Regras financeiras

- Valores monetários são inteiros em centavos; não há floats monetários.
- Preço ausente não é zero.
- Moedas diferentes não são somadas nem convertidas.
- Montagem com custo indeterminado não pode ser declarada dentro do orçamento.
- Desempates do ranking são determinísticos; preços desconhecidos não são
  tratados como os menores preços.

## JSON e serialização

- `null` representa informação ausente/desconhecida.
- `total_price_cents` é `null` quando o custo é indeterminado.
- A API aceita e retorna JSON UTF-8.
- A documentação interativa fica em `/docs` e o schema em `/openapi.json`.
