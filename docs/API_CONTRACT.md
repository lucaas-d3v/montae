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
| GET | `/r/{price_id}` | Implementado; saída para a loja (302) |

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
      "notes": null,
      "spec_conflicts": [],
      "image_url": null,
      "image_source_url": null,
      "image_verified_at": null,
      "price_cents": 69999,
      "price_currency": "BRL",
      "price_store": "KaBuM!",
      "price_source": "página do produto",
      "price_url": "https://www.kabum.com.br/produto/998284/...",
      "price_updated_at": "2026-10-25T16:47:22Z",
      "price_in_stock": true,
      "price_note": "Preço regular; valor à vista/PIX: R$ 594,99.",
      "price_freshness": "aging",
      "prices": [
        {
          "id": "cpu-exemplo-kabum",
          "component_id": "cpu-exemplo",
          "store": "KaBuM!",
          "price_cents": 69999,
          "currency": "BRL",
          "last_updated_iso8601": "2026-10-25T16:47:22Z",
          "source": "página do produto",
          "url": "https://www.kabum.com.br/produto/998284/...",
          "in_stock": true,
          "note": "Preço regular; valor à vista/PIX: R$ 594,99.",
          "freshness": "aging"
        }
      ]
    }
  ],
  "catalog": {
    "state": "loaded",
    "format_version": 2,
    "updated_at": "2026-10-25T16:48:13Z",
    "component_count": 1,
    "price_count": 1,
    "fresh_price_days": 30,
    "max_price_age_days": 90,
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

Cada componente pode expor, como campos opcionais:

- `image_url`: caminho de imagem servida pelo próprio projeto (por exemplo
  `/img/products/<component_id>.jpg`) ou URL `https://` absoluta de imagem
  verificada;
- `image_source_url`: página de origem verificável da imagem;
- `image_verified_at`: data (`YYYY-MM-DD`) da última verificação da imagem.

A ausência de `image_url` (ou o valor `null`) não impede o carregamento nem a
seleção do componente; o frontend deve usar um fallback visual discreto por
categoria.

Cada componente expõe `spec_conflicts`: uma lista de divergências registradas
entre título, descrição, especificações e FAQ da mesma página. Uma configuração
que selecione um componente com conflito não é recomendada, mesmo que os demais
estados estejam confirmados.

Preços de cada componente:

- `prices`: todos os registros do componente, na ordem do catálogo, com `id`
  estável (usado em [`GET /r/{price_id}`](#get-rprice_id)), loja, valor em centavos, moeda, `last_updated_iso8601` (o `observed_at` do arquivo),
  fonte, URL exata do anúncio, disponibilidade observada, nota e `freshness`;
- `price_*`: o registro em destaque, que é o primeiro em BRL ou, sem BRL, o
  primeiro registrado; todos `null` quando o componente não tem preço;
- `freshness`/`price_freshness`: `fresh`, `aging` ou `stale`, calculado contra o
  instante da resposta (ver [Freshness](#freshness)); `null` quando a data não é
  avaliável.

`catalog.fresh_price_days` e `catalog.max_price_age_days` são as janelas em vigor.
Dentro de uma montagem, os componentes vêm sem preço (`price_*` nulos e `prices`
vazio). O endpoint não tem paginação.

O catálogo ativo embarcado (`data/catalog.json`) possui **49 componentes e 50
preços** (40 KaBuM!, 10 Amazon Brasil): 6 CPUs, 11 placas-mãe, 9 memórias, 8 SSDs,
5 fontes, 4 GPUs, 3 coolers e 3 gabinetes. Todo componente ativo tem ao menos um
preço. `data/catalog-archive.json` guarda as peças sem preço no mesmo formato e
nunca é servido pela API. Os testes de integração conferem esses invariantes e a
integridade referencial.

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
- `must_use_existing` (opcional): lista de IDs do catálogo, no máximo um por
  categoria. Cada peça entra em toda montagem gerada, e o motor completa o resto
  com as mesmas regras de compatibilidade, fonte, preço e freshness. Uma GPU
  fixada é usada mesmo com CPU que documenta iGPU. Peça sem preço, vencida,
  indisponível ou acima do orçamento não é trocada: a montagem vai para
  `review_candidates` com o motivo. Se as peças forem incompatíveis entre si ou
  com o resto do catálogo, a resposta é `422 NO_CONFIG_MATCH`. ID inexistente,
  repetido, segunda peça da mesma categoria ou componente que não faz parte de
  uma montagem retornam `422 VALIDATION_ERROR` com `loc`
  `["body", "must_use_existing", índice]`.
- `prefer_lower_price` (opcional): booleano, padrão `true`. Preservado para a
  ordenação/score; não altera os critérios de elegibilidade.
- Campos desconhecidos são rejeitados com `422 VALIDATION_ERROR`.

Query params de paginação, independentes para as duas listas:

- `config_page` e `config_page_size` (padrão `1` e `20`);
- `review_page` e `review_page_size` (padrão `1` e `20`);
- página mínima `1`; tamanho mínimo `1` e máximo `100`. Valores fora dos limites
  retornam `422 VALIDATION_ERROR`.

### Critérios de resposta

O motor mantém estados independentes:

- `compatibility`: compatibilidade dos componentes (CPU × placa-mãe,
  RAM × placa-mãe, cooler × CPU, gabinete × placa-mãe e GPU);
- `psu_adequacy`/`psu_assessment`: adequação da fonte, sem apagar a
  compatibilidade confirmada quando faltar consumo de placa-mãe, RAM ou SSD;
- `financial_status`: orçamento e preços;
- `recommendation_status`: resultado combinado (`recommended` ou `review`).

Toda configuração gerada é completa: CPU, placa-mãe, RAM, armazenamento, cooler,
gabinete, fonte e, quando a CPU não comprova gráficos integrados, GPU discreta com
interface PCI Express documentada. Sem caminho de vídeo confirmado, a geração é
rejeitada (`missing_required:gpu`). O `id` concatena os IDs de todos os
componentes selecionados na ordem CPU, placa-mãe, RAM, armazenamento, GPU (quando
presente), cooler, gabinete e fonte.

Uma configuração entra em `configs` somente quando **todos** os critérios
abaixo são verdadeiros:

- `compatibility == "confirmed"`;
- `psu_adequacy` é `adequate_by_model` ou `confirmed`;
- `financial_status == "within_budget"`;
- `total_price_cents` conhecido;
- nenhum preço ausente na moeda solicitada;
- nenhum preço `stale` (preço `aging` é aceito, com aviso);
- nenhum preço apenas em outra moeda (`incomparable_price_component_ids`
  vazio);
- nenhum conflito de especificação (`spec_conflict_component_ids` vazio);
- nenhuma peça cujo preço selecionado foi observado com `in_stock: false`
  (`out_of_stock_component_ids` vazio). Disponibilidade desconhecida (`null`)
  não impede a recomendação.

### Busca e limite de combinações

O resultado não depende da ordem dos componentes no catálogo:

1. cada lista de componentes é ordenada por preço na moeda pedida (sem preço por
   último) e, em empate, pelo `id`;
2. antes do produto cartesiano, a busca tira as peças que não cabem no orçamento
   nem com a opção mais barata de cada outra categoria (CPU e GPU contam como par
   quando a CPU não tem gráficos integrados comprovados). Nenhuma montagem dentro
   do orçamento perde peça nessa poda;
3. a busca roda em passadas que dividem o mesmo limite de 50.000 combinações:
   primeiro as peças que podem ser recomendadas (com preço atual, sem conflito,
   não indisponíveis) e que cabem no orçamento; depois todas as que cabem; por
   fim todas. Cada passada só visita combinações novas. Assim o limite é gasto
   primeiro no que pode ser recomendado, e o que sobra preenche
   `review_candidates`;
4. em cada passada, o limite é dividido entre as CPUs (as de ramo menor primeiro,
   passando o que sobra às seguintes) e, em cada CPU, entre as GPUs compatíveis.
   Toda CPU e toda GPU compatível entram na busca; dentro de cada ramo, as
   combinações seguem a ordem das listas, das mais baratas para as mais caras.

A resposta `200` informa:

- `generated_total`: montagens geradas (recomendadas mais em revisão), igual à
  soma de `configs_pagination.total` e `review_candidates_pagination.total`;
- `limit_reached`: `true` quando a busca parou no limite e parte das combinações
  não foi visitada. Mesmo assim as recomendadas podem estar completas, porque a
  primeira passada vem antes das demais.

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
      "id": "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
      "cpu": { "...": "Component" },
      "motherboard": { "...": "Component" },
      "ram": [{ "...": "Component" }],
      "storage": [{ "...": "Component" }],
      "gpu": null,
      "psu": { "...": "Component" },
      "cooler": { "...": "Component" },
      "case": { "...": "Component" },
      "compatibility": "confirmed",
      "compatibility_notes": [],
      "compatibility_checks": [
        {
          "rule": "cpu_motherboard",
          "status": "confirmed",
          "reason": "socket match",
          "code": "socket_match"
        },
        {
          "rule": "ram",
          "status": "confirmed",
          "reason": "ram type/slots compatible",
          "code": "ram_compatible"
        },
        {
          "rule": "cooler",
          "status": "confirmed",
          "reason": "cooler socket compatible",
          "code": "cooler_socket_match"
        },
        {
          "rule": "case",
          "status": "confirmed",
          "reason": "case form factor compatible",
          "code": "case_form_match"
        }
      ],
      "psu_adequacy": "adequate_by_model",
      "psu_assessment": {
        "psu_component_id": "psu1",
        "psu_watts": 500,
        "adequacy": "adequate_by_model",
        "reason": "psu wattage 500 W meets the required 241 W (185 W estimate + 30% headroom)",
        "code": "psu_wattage_sufficient",
        "method": "psu-v1",
        "safety_margin_percent": 30,
        "published_watts": 135,
        "allowance_watts": 50,
        "subtotal_watts": 185,
        "safety_margin_watts": 56,
        "required_watts": 241,
        "power_data_complete": true,
        "missing_component_ids": [],
        "estimates": [
          {
            "component_id": "cpu1",
            "component_type": "cpu",
            "watts": 135,
            "basis": "published",
            "source": "tdp_watts"
          },
          {
            "component_id": "mb1",
            "component_type": "motherboard",
            "watts": 30,
            "basis": "model_estimate",
            "source": "category_allowance"
          },
          {
            "component_id": "ram1",
            "component_type": "ram",
            "watts": 5,
            "basis": "model_estimate",
            "source": "category_allowance"
          },
          {
            "component_id": "st1",
            "component_type": "storage",
            "watts": 5,
            "basis": "model_estimate",
            "source": "category_allowance"
          },
          {
            "component_id": "cooler1",
            "component_type": "cooler",
            "watts": 5,
            "basis": "model_estimate",
            "source": "category_allowance"
          },
          {
            "component_id": "case1",
            "component_type": "case",
            "watts": 5,
            "basis": "model_estimate",
            "source": "category_allowance"
          }
        ]
      },
      "recommendation_status": "recommended",
      "financial_status": "within_budget",
      "total_price_cents": 255000,
      "known_subtotal_cents": 255000,
      "currency": "BRL",
      "price_freshness": "aging",
      "oldest_price_observed_at": "2026-10-25T16:47:22Z",
      "price_notice": "Preço visto em 25/10/2026 — confira na loja.",
      "missing_price_component_ids": [],
      "stale_price_component_ids": [],
      "aging_price_component_ids": ["cpu1", "mb1", "ram1", "st1", "cooler1", "case1", "psu1"],
      "incomparable_price_component_ids": [],
      "spec_conflict_component_ids": [],
      "out_of_stock_component_ids": [],
      "power_missing_component_ids": []
    }
  ],
  "configs_pagination": {
    "page": 1,
    "page_size": 20,
    "total": 1,
    "total_pages": 1,
    "has_next": false,
    "next_page": null
  },
  "review_candidates": [],
  "review_candidates_pagination": {
    "page": 1,
    "page_size": 20,
    "total": 0,
    "total_pages": 0,
    "has_next": false,
    "next_page": null
  },
  "explanation": null,
  "generated_total": 1,
  "limit_reached": false
}
```

Exemplo de resposta `200` sem recomendação (pode ocorrer com o catálogo real):

```json
{
  "configs": [],
  "configs_pagination": {
    "page": 1,
    "page_size": 20,
    "total": 0,
    "total_pages": 0,
    "has_next": false,
    "next_page": null
  },
  "review_candidates": [
    {
      "id": "cpu1|mb1|ram1|st1|gpu1|cooler1|case1|psu1",
      "compatibility": "confirmed",
      "compatibility_checks": [
        {
          "rule": "cpu_motherboard",
          "status": "confirmed",
          "reason": "socket match",
          "code": "socket_match"
        }
      ],
      "psu_adequacy": "adequate_by_model",
      "psu_assessment": { "...": "mesmo formato do exemplo recomendado" },
      "recommendation_status": "review",
      "financial_status": "over_budget",
      "total_price_cents": 267657,
      "known_subtotal_cents": 267657,
      "currency": "BRL",
      "price_freshness": "fresh",
      "oldest_price_observed_at": "2026-12-01T12:00:00Z",
      "price_notice": null,
      "missing_price_component_ids": [],
      "stale_price_component_ids": [],
      "aging_price_component_ids": [],
      "incomparable_price_component_ids": [],
      "spec_conflict_component_ids": ["mb1"],
      "out_of_stock_component_ids": [],
      "power_missing_component_ids": [],
      "review_reasons": [
        {
          "code": "over_budget",
          "message": "O total R$ 2.676,57 excede o orçamento; subtotal conhecido: R$ 2.676,57.",
          "rule": null,
          "component_ids": []
        },
        {
          "code": "spec_conflict",
          "message": "Há conflito de especificações registrado para: mb1.",
          "rule": null,
          "component_ids": ["mb1"]
        }
      ]
    }
  ],
  "review_candidates_pagination": {
    "page": 1,
    "page_size": 20,
    "total": 8064,
    "total_pages": 404,
    "has_next": true,
    "next_page": 2
  },
  "explanation": "Nenhuma configuração atende simultaneamente a compatibilidade confirmada, adequação da fonte suficiente (adequate_by_model ou confirmed), preço atual, disponibilidade e orçamento. ...",
  "generated_total": 8064,
  "limit_reached": false
}
```

`review_candidates` contém todas as configurações geradas que não entram em
`configs`, na mesma ordenação determinística. Cada item tem os mesmos campos de
uma configuração recomendada, mais `review_reasons`. A lista é paginada: com o
snapshot de 2026-12-20, o orçamento de R$ 1.000,00 atinge o limite e gera 50.000
candidatos, retornados em páginas de 20 por padrão e no máximo 100.
`configs_pagination` e `review_candidates_pagination` são independentes e
informam o total completo, não apenas o tamanho da página.

### Campos financeiros

- `total_price_cents`: total conhecido, ou `null` quando falta preço.
- `known_subtotal_cents`: soma dos componentes que têm preço na moeda
  solicitada. Não é apresentado como total quando há preço ausente.
- `missing_price_component_ids`: componentes sem preço utilizável na moeda.
- `stale_price_component_ids`: componentes com preço `stale` (mais antigo que
  `max_price_age_days`).
- `aging_price_component_ids`: componentes com preço `aging` (entre
  `fresh_price_days` e `max_price_age_days`). Não impedem a recomendação.
- `price_freshness`: pior estado entre os preços da montagem (`stale` > `aging` >
  `fresh`); `null` quando nenhum preço é avaliável.
- `oldest_price_observed_at`: `observed_at` do preço mais antigo da montagem,
  como está no catálogo; `null` sem preços.
- `price_notice`: `"Preço visto em DD/MM/AAAA — confira na loja."`, com a data do
  preço mais antigo no horário de Brasília, quando `price_freshness` é `aging`;
  `null` nos demais casos.
- `incomparable_price_component_ids`: componentes cujo único preço está em outra
  moeda; não há conversão.
- `spec_conflict_component_ids`: componentes com conflito de especificação
  registrado no catálogo.
- `out_of_stock_component_ids`: componentes cujo preço selecionado foi observado
  com `in_stock: false`.
- `financial_status`:
  - `within_budget`: total conhecido e `total_price_cents <= budget_cents`;
  - `over_budget`: total conhecido e `total_price_cents > budget_cents`;
  - `indeterminate`: ao menos um preço ausente; o total não é parcial nem zero.

Preços em outra moeda não preenchem a moeda solicitada e não são convertidos.
O orçamento é inclusivo.

### Campos de potência

`psu_adequacy` é `adequate_by_model`, `confirmed`, `unknown` ou `insufficient`.
Ele é independente de `compatibility`: faltar consumo de placa-mãe, RAM ou SSD
não apaga uma compatibilidade de socket/memória confirmada.

- `adequate_by_model`: a estimativa documentada — valores publicados, allowances
  de modelo e margem de 30% — indica potência suficiente. Este é o estado
  positivo produzido pela metodologia `psu-v1` atual.
- `confirmed`: reservado a evidência direta do consumo real ou do comportamento
  elétrico da fonte. `psu-v1` não coleta esse tipo de evidência e, portanto, não
  emite `confirmed`; ele nunca deve ser usado para mascarar uma estimativa.
- `unknown`: faltam dados essenciais (por exemplo, consumo de CPU/GPU ou potência
  nominal da fonte) para concluir.
- `insufficient`: os dados disponíveis já indicam que a fonte não satisfaz a
  potência requerida.

As contagens de diagnóstico do motor separam esses quatro estados; um resultado
estimado não é contabilizado como `confirmed` nem como `unknown`.

`psu_assessment` expõe a metodologia `psu-v1`:

- `psu_component_id` e `psu_watts`: fonte escolhida e potência nominal publicada;
- `published_watts`: soma dos valores publicados de CPU/GPU e demais
  componentes que tenham consumo explícito;
- `allowance_watts`: soma das allowances de modelo (não são specs do produto);
- `subtotal_watts`, `safety_margin_percent`, `safety_margin_watts` e
  `required_watts`: estimativa, margem de 30% e total exigido;
- `power_data_complete` e `missing_component_ids`: dados críticos ausentes;
- `estimates`: por componente, `watts`, `basis` (`published` ou
  `model_estimate`) e `source`.

Allowances de modelo: placa-mãe 30 W, cada RAM 5 W, cada armazenamento 5 W,
cooler 5 W, gabinete/ventoinhas 5 W e outros 5 W. CPU e GPU não têm allowance
padrão: sem valor publicado, a adequação fica `unknown`, salvo se o limite
inferior já exceder a fonte (`insufficient`). A comparação usa a potência
nominal, sem inventar eficiência ou picos transitórios.

### Motivos em `review_reasons`

- `compatibility_unknown`: uma verificação de componente está `unknown`; `rule`
  identifica `cpu_motherboard`, `ram`, `cooler`, `case` ou `gpu`.
- `psu_unknown`: a adequação da fonte permaneceu `unknown`; `rule` é `psu` e
  `component_ids` lista exatamente os componentes sem consumo publicado, quando
  for o caso.
- `psu_insufficient`: a fonte é comprovadamente insuficiente para o limite
  inferior calculado. Essas configurações são rejeitadas pelo motor e não
  aparecem nem em `configs` nem em `review_candidates`.
- `over_budget`: total conhecido acima do orçamento.
- `cost_indeterminate`: falta preço na moeda; `component_ids` lista os
  componentes afetados.
- `stale_price`: preço `stale`; `component_ids` lista os componentes. Preço
  `aging` não gera motivo de revisão: aparece em `price_notice`.
- `incomparable_price`: há preço apenas em outra moeda; não houve conversão.
- `spec_conflict`: um componente selecionado tem divergência de especificação
  registrada.
- `out_of_stock`: o preço selecionado de um componente foi observado com
  `in_stock: false`; `component_ids` lista os componentes. Disponibilidade
  desconhecida não gera motivo.
- `not_recommended`: fallback genérico quando nenhum outro motivo se aplica.

`explanation` resume as contagens e o primeiro candidato na ordem determinística
quando `configs` está vazio. Se houver recomendações, `explanation` é `null`;
os candidatos excluídos, se houver, continuam em `review_candidates` com seus
motivos.

### Freshness

A idade do preço é medida contra o **tempo atual**, não contra `updated_at` do
catálogo; um catálogo antigo não faz preços antigos parecerem atuais.

| Estado | Idade do preço | Efeito |
| --- | --- | --- |
| `fresh` | até `fresh_price_days` (padrão 30 dias), inclusive | recomendável |
| `aging` | acima de `fresh_price_days` até `max_price_age_days` (padrão 90), inclusive | recomendável; `price_notice` pede para conferir na loja |
| `stale` | acima de `max_price_age_days` | não entra em `configs`; fica em `review_candidates` com `stale_price` |

A comparação é contínua: exatamente 30 dias é `fresh` e 30 dias e 1 µs é `aging`;
exatamente 90 dias é `aging` e qualquer instante depois é `stale`. As janelas são
configuradas por `MONTADOR_PRICE_FRESH_DAYS` e `MONTADOR_PRICE_MAX_AGE_DAYS`;
`fresh_price_days` maior que `max_price_age_days` impede o startup.

### Formato de `compatibility_checks`

Cada verificação tem:

```json
{
  "rule": "ram",
  "status": "unknown",
  "reason": "insufficient data for memory compatibility",
  "code": "missing_memory_type"
}
```

`rule` pode ser `cpu_motherboard`, `ram`, `cooler`, `case` ou `gpu`. PSU não é
uma verificação de compatibilidade de componente: sua adequação fica em
`psu_assessment`. Os campos `reason` e `code` são diagnósticos; não substituem o
status.

## Regras de compatibilidade

- CPU × motherboard: compara socket quando ambos existem. Se não houver socket
  em ambos, usa plataforma somente quando as duas são conhecidas. Sem dados
  suficientes, retorna `unknown`.
- RAM × motherboard: compara `ram_type`/`memory_type` quando ambos existem
  (case-insensitive). Verifica `ram_slots`/`memory_slots` quando presentes.
  Para módulos `ecc_type: "registered"`/RDIMM, exige suporte explícito
  `ecc_support` na motherboard; sem esse dado, retorna `unknown`. Se a placa
  documentar que não suporta ECC registrada, retorna `incompatible`.
- PSU: não é uma checagem de compatibilidade de componente. A adequação usa
  `psu-v1` (valores publicados de CPU/GPU, allowances documentadas, margem de
  30% e comparação com a potência nominal). Se o limite inferior conhecido já
  exceder a fonte, a montagem é rejeitada como `psu_insufficient`; se faltar
  consumo crítico, a adequação fica `unknown` sem inventar TDP.
- GPU: exigida quando a CPU não documenta gráficos integrados. A interface deve
  ser PCI Express documentada; ausência do dado é `unknown` e interface não PCI
  Express é `incompatible`. A GPU é selecionada antes dos demais laços e entra no
  total e no `id`.
- Cooler × CPU: sockets normalizados; ausência de dados é `unknown`. Quando ambos
  publicam TDP/capacidade térmica, capacidade abaixo do TDP da CPU é
  `incompatible`.
- Gabinete × placa-mãe: form factors normalizados com hierarquia ATX > Micro-ATX
  > Mini-ITX. Um gabinete ATX aceita placas menores; o inverso não é presumido.
- `incompatible` nunca aparece em `configs` nem em `review_candidates`; gera uma
  rejeição interna. Dados ausentes rebaixam para revisão, não viram
  incompatibilidade.

## Erros de recommend

`422 NO_CONFIG_MATCH` para zero configurações geradas:

```json
{
  "error_code": "NO_CONFIG_MATCH",
  "message": "Não foi possível gerar nenhuma configuração com o catálogo atual.",
  "details": "catálogo=empty; componentes=0; explicação do catálogo: ...; configurações geradas=0; recomendadas=0; em revisão=0; compatibilidade confirmada=0; compatibilidade desconhecida=0; fonte adequada pelo modelo=0; fonte confirmada=0; fonte desconhecida=0; fonte insuficiente=0; dentro do orçamento=0; acima do orçamento=0; custo indeterminado=0; limite_atingido=false; rejeições: missing_required:cpu=1"
}
```

As contagens `fonte ...` refletem as configurações geradas. Fontes
`insufficient` são rejeitadas antes de virar configuração e aparecem em
`rejeições` como `psu_insufficient`; por isso `fonte insuficiente` pode
permanecer `0` mesmo quando há rejeições desse tipo. Estados estimados são
contados somente em `fonte adequada pelo modelo`, nunca em `fonte confirmada` ou
`fonte desconhecida`.

`422 VALIDATION_ERROR` para JSON inválido, campos ausentes, orçamento negativo,
moeda desconhecida, campos extras ou tipos incorretos.

## GET /r/{price_id}

Saída para a loja. Toda oferta exibida pelo frontend aponta para esta rota, nunca
direto para a loja.

- `302 Found` com `Location` igual a `affiliate_url` do registro, ou à `url` do
  anúncio quando não há link de afiliado; `Cache-Control: no-store` e
  `X-Robots-Tag: noindex, nofollow`; corpo vazio.
- `404 NOT_FOUND` com `message` `"Oferta não encontrada."` para id inexistente, ou
  `"Oferta sem link registrado."` quando o registro não tem `url` nem
  `affiliate_url`.
- Só `GET`; outros métodos recebem `405` com `Allow: GET`.

Cada redirecionamento grava uma linha de log, no alvo `montae::offer_click`, cuja
mensagem é um JSON com exatamente estes campos:

```json
{"event":"offer_click","price_id":"cpu-exemplo-kabum","component_id":"cpu-exemplo","store":"KaBuM!","destination":"listing","at":"2026-12-20T15:00:00Z"}
```

`destination` é `affiliate` ou `listing`. Não há IP, user agent, referrer, cookie
nem identificador da pessoa. O log de acesso HTTP continua registrando só
método, caminho, status e latência.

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

## Limites de transporte

- Corpo de `recommend` acima de 1 MiB: `413 PAYLOAD_TOO_LARGE`.
- Corpo de `recommend` não recebido em 30 s: `408 HTTP_408`.
- JSON com mais de 1.000 níveis de aninhamento: `400 BAD_REQUEST`.
- Corpo sem `Content-Type` JSON (`application/json` ou `application/*+json`) não é interpretado:
  `422 VALIDATION_ERROR`.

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
- `NOT_IMPLEMENTED`
- `NOT_FOUND`
- `METHOD_NOT_ALLOWED`
- `BAD_REQUEST`
- `PAYLOAD_TOO_LARGE`
- `HTTP_<status>` para outros erros HTTP encaminhados pelo framework.

## Catálogo e dados

O formato do arquivo, o procedimento de atualização, as fontes verificadas e as
limitações do snapshot estão em `README.md` e em `data/catalog.json`. O arquivo
é validado no startup; preços são inteiros em centavos, com URL exata do
anúncio, loja, moeda, `observed_at` com timezone e fonte técnica em `notes`.
Divergências de especificação ficam em `spec_conflicts`. Não há atualização
automática de preços, scraping contínuo nem banco de dados.

### Versões do arquivo

- `format_version: 2` (atual): cada registro de preço tem `id` obrigatório,
  único no arquivo, com letras minúsculas, dígitos e hífens simples (até 120
  caracteres), como `cpu-exemplo-kabum`.
- `format_version: 1`: ainda aceito. O registro não pode ter `id`; o loader
  deriva um a partir de `component_id` e `store` (minúsculas, acentos comuns
  removidos, o resto vira hífen) e acrescenta `-2`, `-3`... aos repetidos, na
  ordem do arquivo. `catalog.format_version` informa a versão do arquivo lido.

`affiliate_url` é opcional nas duas versões e, quando presente, precisa ser
`https`, diferente de `url`, sem credenciais, e ter o host igual ao domínio
registrável do anúncio (`kabum.com.br` para `www.kabum.com.br`,
`mercadolivre.com.br` para `produto.mercadolivre.com.br`) ou um subdomínio dele. Sem `url`, o
registro com `affiliate_url` é rejeitado. Links de rede de afiliados em outro
domínio não são aceitos. Detalhes em `docs/AFFILIATES.md`.
