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
| GET | `/r/{price_id}` | Implementado; registra clique anônimo e redireciona (`302`) |
| POST | `/api/v1/mount/recommend` | Implementado |
| POST | `/api/v1/mount/check` | Implementado |
| POST | `/api/v1/mount/compare` | `501 NOT_IMPLEMENTED` |

## GET /health

Responde se a aplicação tem produto para servir, e não só se o processo está vivo.

```json
{
  "status": "ok",
  "catalog_state": "loaded",
  "prices": {
    "state": "current",
    "total": 50,
    "aging": 0,
    "stale": 0,
    "expiring_soon": 0,
    "unavailable": 9,
    "availability_unknown": 0,
    "fresh_days": 7,
    "max_age_days": 30,
    "oldest_observed_at": "2026-12-20T15:37:00Z"
  }
}
```

| HTTP | `status` | Quando | Motivo |
| --- | --- | --- | --- |
| `200` | `ok` | Catálogo carregado e nenhum preço vencido (`current`, `aging` ou `expiring`) | |
| `200` | `degraded` | Catálogo carregado, com preço vencido ou sem nenhum preço | O catálogo segue navegável; reiniciar não resolve, quem monitora precisa agir |
| `503` | `unavailable` | Catálogo ausente ou vazio (`catalog_state`) | Sem produto a servir: a plataforma não deve considerar o serviço saudável |

Um arquivo de catálogo inválido impede o início do processo, então não chega a esse estado.

`prices.state`: `current` (todos até 7 dias), `aging` (algum entre 8 e 30 dias, ainda recomendável com aviso),
`expiring` (algum vence em até 10 dias da janela máxima de 30 dias), `stale` (algum acima de 30 dias) ou `none` (sem preços).
Um preço com data de observação no futuro conta como vencido (`stale`).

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
      "image_url": "/img/products/cpu-intel-xeon-e5-2650-v4.jpg",
      "image_source_url": "https://www.kabum.com.br/produto/998284/processador-intel-xeon-e5-2650-v4-30mb-cache-2-20-ghz-socket-2011-3-12-core-oem",
      "image_verified_at": "2026-10-27"
    }
  ],
  "catalog": {
    "state": "loaded",
    "format_version": 2,
    "updated_at": "2026-12-20T15:47:11Z",
    "component_count": 1,
    "price_count": 1,
    "fresh_price_days": 7,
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

O endpoint expõe os registros individuais de preço em `prices` e os campos do preço em destaque
(`price_id`, `price_cents`, `pix_price_cents`, `import_tax_cents`, `price_currency`, `price_store`, `price_source`, `price_url`,
`price_updated_at`, `price_freshness`, `price_in_stock`, `price_note`, `price_origin`). `pix_price_cents`
é opcional (em centavos, `> 0` e `<= price_cents`). Orçamento, subtotal, status financeiro e ordenação usam
`price_cents`, salvo se o pedido traz `pay_with_pix: true`: aí vale o preço no PIX nas ofertas que o informam e o normal
nas demais, tanto para somar quanto para escolher a oferta. `pix_price_id` é a oferta escolhida nesse caso; pode ser de
outra loja, e está em `prices`.

Quando uma peça tem várias ofertas, o destaque e o motor usam a mais barata entre as que estão em estoque e dentro da
validade; sem nenhuma assim, a mais barata das restantes. `price_id` identifica essa oferta em `/r/{price_id}`.
`import_tax_cents` é `null` em oferta nacional; em oferta importada, é o imposto **estimado já somado** em
`price_cents` (ver `docs/process/OFERTAS.md`). `origin` é `manual` (página da loja) ou `api` (API oficial de afiliados).
Oferta da Amazon só vale com `origin: "api"`: o catálogo com preço dela digitado à mão é recusado (`docs/AFFILIATES.md`).
`sold_by` diz quem vende: `store` (a própria loja), `official` (loja com selo de oficial dentro de um marketplace, como a Terabyte na Shopee), `partner` (outro vendedor dentro dela) ou `null` (a página não deixa
claro). `seller` é o nome do vendedor oficial ou parceiro, como a loja mostra; `null` nos outros casos. `store_price_id` e `store_pix_price_id` são as ofertas escolhidas com `store_sold_only`, no cartão e no PIX, ou `null`.

`build_status` diz o que dá para fazer hoje com a peça, pelas mesmas regras de `/api/v1/mount/recommend`, sem limite de
orçamento, no cartão e com qualquer vendedor. É `null` nos componentes dentro de uma montagem.

| `build_status` | Significado |
| --- | --- |
| `ready` | À venda avulsa e entra em pelo menos uma montagem recomendada com tudo confirmado. |
| `kit_only` | Só entra em montagem recomendada comprada em um dos `kit_ids`, que pode ter risco. |
| `unconfirmed` | Está à venda, mas nenhuma montagem com ela pode ser recomendada: falta par confirmado ou a ficha se contradiz. A interface avisa antes de a pessoa escolhê-la. |
| `unavailable` | Nenhuma oferta em estoque e dentro da validade, nem avulsa nem em kit. Não diz nada sobre compatibilidade. |

O endpoint não tem paginação. Os componentes vêm na ordem do arquivo; quem lista decide a ordem a partir de `build_status`.

O snapshot embarcado possui **67 componentes, 3 kits e 72 preços**: 9 CPUs, 12 placas-mãe, 11 memórias, 12 SSDs, 6 fontes,
9 GPUs, 4 coolers e 4 gabinetes, com 59 preços da KaBuM! e 13 da Terabyte. Dois pares de memória
(`pair_of`) somam 2 itens e 3 preços calculados à resposta. O teste de integração exige
pelo menos 49 componentes e confere a integridade referencial.

## GET /r/{price_id}

Redireciona para a oferta registrada no catálogo (`affiliate_url` quando válido, senão `url`), sem aceitar destino externo via query string ou header.

- `302 Found`: cabeçalhos `Location` (URL exata do catálogo), `Cache-Control: no-store`, `X-Robots-Tag: noindex, nofollow` e corpo vazio.
- `404 Not Found`: `{ "error_code": "NOT_FOUND", "message": "Oferta não encontrada." | "Oferta sem link registrado.", "details": null }`.
- Outros métodos: `405 Method Not Allowed` com `Allow: GET`.

Cada redirecionamento emite uma linha JSON estruturada no alvo de log `montae::offer_click` com `event`, `price_id`, `component_id`, `store`, `destination` (`"affiliate"` ou `"listing"`) e `at` (UTC ISO 8601). Nenhum IP, user agent, referrer, cookie ou identificador pessoal é gravado.

## POST /api/v1/mount/recommend

Request:

```json
{
  "budget_cents": 300000,
  "currency": "BRL",
  "must_use_existing": [],
  "owned_component_ids": [],
  "prefer_lower_price": true
}
```

Campos:

- `budget_cents` (obrigatório): inteiro `>= 0`, em centavos.
- `currency` (opcional): `BRL` (padrão), `USD` ou `EUR`. Não há conversão.
- `must_use_existing` (opcional): lista de IDs do catálogo (no máximo um por categoria de montagem) que devem estar presentes em toda configuração gerada; o motor completa as demais peças com as mesmas regras. IDs inexistentes, repetidos, categoria repetida ou peça que não participa da montagem retornam `422 VALIDATION_ERROR`. Quando nenhuma montagem compatível combina todas as peças fixadas, retorna `422 NO_CONFIG_MATCH`.
- `owned_component_ids` (opcional): lista de IDs do catálogo (no máximo um por categoria de montagem) das peças que a pessoa já tem. Elas também ficam fixas em toda configuração gerada, mas **custam zero**: `total_price_cents`, `financial_status`, a ordenação, `picks`, `cheapest_available` e a paginação consideram só o que falta comprar, e o orçamento vale só para esse restante. Falta de preço, preço vencido, preço em outra moeda ou falta de estoque **da peça já tenho** não impedem a recomendação nem entram nas listas de preço; compatibilidade, adequação da fonte e conflito de especificação continuam valendo para ela. As mesmas validações de `must_use_existing` valem (ID existente, um por categoria — contando as duas listas juntas — e peça que participa da montagem), e um ID presente nas duas listas retorna `422 VALIDATION_ERROR`. A peça nunca aparece com preço zero de loja: cada configuração traz `owned_component_ids` com os IDs dela (omitido quando a lista do pedido é vazia ou ausente, caso em que a resposta é idêntica à anterior a este campo).
- `pay_with_pix` (opcional): booleano, padrão `false`. Orçamento, totais e escolha de oferta pelo preço no PIX.
- `store_sold_only` (opcional): booleano, padrão `false`. É o modo seguro do site: só valem ofertas nacionais com
  `sold_by` `store` ou `official`. Peça sem oferta assim sai da busca; se foi fixada em `must_use_existing`, entra sem preço.
- `usage` (opcional): `games` (padrão) ou `work`. Muda só a nota que escolhe `picks`, `without_risk` e `next_upgrade`: em
  `work`, a placa de vídeo não vale pontos (`docs/DESEMPENHO.md`). Elegibilidade e `configs` não mudam. Outro valor retorna
  `422 VALIDATION_ERROR`.
- `prefer_lower_price` (opcional): booleano, padrão `true`. Preservado para a
  ordenação/score; não altera os critérios de elegibilidade.
- Campos desconhecidos são rejeitados com `422 VALIDATION_ERROR`.

A resposta traz, além das listas completas:

- `picks`: até três opções em destaque, da mais barata para a mais cara. `kind` é `cheapest`, `balanced` ou `best`, e
  `config` tem o mesmo formato de um item de `configs`. Critérios em `docs/DESEMPENHO.md`. Vazia quando nada é recomendado.
  `cheapest` é a opção mais em conta que ainda serve para o mesmo que a `best`, e não a mais barata que existe: ela pode faltar.
- `cheapest_within_budget`: a montagem mais barata que cabe, quando ela não está em `picks`; senão, `null`. A interface precisa
  mostrá-la, com o risco antes do preço, sem pôr em destaque.
- `picks`, `cheapest_available` e `next_upgrade` só trazem `gpu_outpaces_cpu: true` quando as peças fixadas
  (`must_use_existing` ou `owned_component_ids`) não deixam alternativa. `configs` traz todas as montagens, na ordem de
  preço, com esse campo em cada uma: por isso a primeira pode não ser a `cheapest`.
- `picks` e `next_upgrade` só trazem SSD com menos de 240 GB quando ele é o PC mais barato de todos (e, em `games`, sem
  placa de vídeo) ou quando o orçamento ou as peças fixadas não deixam alternativa. `configs` continua com todos.
- `cheapest_available`: só quando nada cabe no orçamento, a montagem recomendável mais barata do catálogo; senão, `null`.
- `next_upgrade`: a montagem acima do orçamento que mais rende por real a mais que a melhor opção, ou `null`. `config` tem
  o formato de um item de `configs`, com `financial_status: "over_budget"`; `over_budget_cents` é quanto o total passa do
  orçamento; `improved` lista o que melhora (`cpu`, `ram`, `storage`, `gpu`). Nada dessa lista piora, e fora o preço a
  montagem atende a todos os critérios de recomendação. Regras em `docs/DESEMPENHO.md`.
- `pix_upgrade`: a melhor opção com o mesmo orçamento pago no PIX, quando ela rende bem mais que a `best` do cartão ou
  quando só no PIX alguma montagem cabe; senão, `null`. Sempre `null` com `pay_with_pix: true`. `config` tem o formato de um
  item de `configs`, com o total no PIX; `improved` e `reduced` listam o que melhora e o que piora (`cpu`, `ram`,
  `storage`, `gpu`), e vêm vazias quando nada cabe no cartão. A interface precisa mostrar o que piora.
- `limit_reached`: a busca parou antes do fim. `review_candidates` pode estar incompleta. As montagens confirmadas, dentro
  ou acima do orçamento, são percorridas primeiro e têm limite próprio, de 200.000 combinações; as por confirmar só
  entram enquanto o total não passa de 50.000 (`tests/engine_coverage.rs`). A soma dos dois `total` é o número de montagens geradas.

Todo componente tem `short_name`, o nome curto para listas. Sem um no catálogo, repete `name`.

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
interface PCI Express documentada. Uma CPU com gráficos integrados aparece em montagens sem GPU e
também com cada GPU do catálogo. Sem caminho de vídeo confirmado, a geração é
rejeitada (`missing_required:gpu`). O `id` concatena os IDs de todos os
componentes selecionados na ordem CPU, placa-mãe, RAM, armazenamento, GPU (quando
presente), cooler (quando comprado à parte), gabinete e fonte.

Quando a CPU tem `included_cooler`, a montagem usa o cooler que vem na caixa: `cooler` é `null`, nada entra no total e o
nome fica em `cpu.included_cooler`. Um cooler do catálogo só entra com essa CPU se estiver em `must_use_existing` ou em
`owned_component_ids`.

Uma configuração entra em `configs` somente quando **todos** os critérios
abaixo são verdadeiros:

- `compatibility == "confirmed"`;
- `psu_adequacy` é `adequate_by_model` ou `confirmed`;
- `financial_status == "within_budget"`;
- `total_price_cents` conhecido;
- nenhum preço ausente na moeda solicitada;
- nenhum preço desatualizado;
- nenhum preço apenas em outra moeda (`incomparable_price_component_ids`
  vazio);
- nenhum conflito de especificação (`spec_conflict_component_ids` vazio).

Os critérios de preço acima valem para as peças que faltam comprar: uma peça em
`owned_component_ids` não entra em `total_price_cents` nem nas listas de preço
(`missing_price_component_ids`, `stale_price_component_ids`,
`aging_price_component_ids`, `unavailable_component_ids`,
`availability_unknown_component_ids`, `incomparable_price_component_ids`), não
conta para `price_freshness`/`oldest_price_observed_at` e é listada em
`owned_component_ids`. Conflito de especificação dela continua em
`spec_conflict_component_ids` e tira a configuração de `configs`.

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
          "reason": "cpu is supported from a minimum bios version",
          "code": "cpu_supported_min_bios"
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
        },
        {
          "rule": "cooler_case",
          "status": "confirmed",
          "reason": "cooler fits the case height",
          "code": "cooler_height_ok"
        }
      ],
      "cpu_support": {
        "cpu_id": "cpu1",
        "status": "supported",
        "min_bios": "7C96v19",
        "bios_unlisted": false,
        "source": "manufacturer",
        "source_url": "https://fabricante.exemplo/lista-de-cpus",
        "checked_at": "2026-12-22"
      },
      "gpu_length_unverified": null,
      "gpu_outpaces_cpu": false,
      "psu_adequacy": "adequate_by_model",
      "psu_assessment": {
        "psu_component_id": "psu1",
        "psu_watts": 500,
        "adequacy": "adequate_by_model",
        "reason": "psu wattage 500 W meets the required 241 W (185 W estimate + 30% headroom)",
        "code": "psu_wattage_sufficient",
        "method": "psu-v2",
        "safety_margin_percent": 30,
        "published_watts": 135,
        "allowance_watts": 50,
        "subtotal_watts": 185,
        "safety_margin_watts": 56,
        "required_watts": 241,
        "gpu_recommended_psu_watts": null,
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
      "missing_price_component_ids": [],
      "stale_price_component_ids": [],
      "incomparable_price_component_ids": [],
      "spec_conflict_component_ids": [],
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
  "explanation": null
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
      "missing_price_component_ids": [],
      "stale_price_component_ids": [],
      "incomparable_price_component_ids": [],
      "spec_conflict_component_ids": ["mb1"],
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
  "explanation": "Nenhuma configuração atende simultaneamente a compatibilidade confirmada, adequação da fonte suficiente (adequate_by_model ou confirmed), preço atual e orçamento. ..."
}
```

`review_candidates` contém todas as configurações geradas que não entram em
`configs`, na mesma ordenação determinística. Cada item tem os mesmos campos de
uma configuração recomendada, mais `review_reasons`. A lista é paginada: o
snapshot atual gera 8.064 candidatos no orçamento de R$ 1.000,00, retornados em
páginas de 20 por padrão e no máximo 100. `configs_pagination` e
`review_candidates_pagination` são independentes e informam o total completo,
não apenas o tamanho da página.

### Campos financeiros

- `total_price_cents`: total conhecido, ou `null` quando falta preço.
- `known_subtotal_cents`: soma dos componentes que têm preço na moeda
  solicitada. Não é apresentado como total quando há preço ausente.
- `missing_price_component_ids`: componentes sem preço utilizável na moeda.
- `stale_price_component_ids`: componentes com preço mais antigo que a janela
  de freshness.
- `incomparable_price_component_ids`: componentes cujo único preço está em outra
  moeda; não há conversão.
- `spec_conflict_component_ids`: componentes com conflito de especificação
  registrado no catálogo.
- `owned_component_ids`: componentes que a pessoa já tem nesta configuração.
  Omitido quando nenhum foi pedido; nunca entram em nenhum campo de preço acima.
- `unavailable_component_ids`: componentes cuja oferta selecionada estava
  indisponível na última observação.
- `availability_unknown_component_ids`: componentes cuja oferta selecionada não
  registra estoque.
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
  positivo produzido pela metodologia `psu-v2` atual.
- `confirmed`: reservado a evidência direta do consumo real ou do comportamento
  elétrico da fonte. `psu-v2` não coleta esse tipo de evidência e, portanto, não
  emite `confirmed`; ele nunca deve ser usado para mascarar uma estimativa.
- `unknown`: faltam dados essenciais (por exemplo, consumo de CPU/GPU ou potência
  nominal da fonte) para concluir.
- `insufficient`: os dados disponíveis já indicam que a fonte não satisfaz a
  potência requerida.

As contagens de diagnóstico do motor separam esses quatro estados; um resultado
estimado não é contabilizado como `confirmed` nem como `unknown`.

`psu_assessment` expõe a metodologia `psu-v2`:

- `psu_component_id` e `psu_watts`: fonte escolhida e potência nominal publicada;
- `published_watts`: soma dos valores publicados de CPU/GPU e demais
  componentes que tenham consumo explícito;
- `allowance_watts`: soma das allowances de modelo (não são specs do produto);
- `subtotal_watts`, `safety_margin_percent`, `safety_margin_watts` e
  `required_watts`: estimativa, margem de 30% e total exigido;
- `gpu_recommended_psu_watts`: potência mínima de fonte publicada pelo fabricante da placa de vídeo
  (`recommended_psu_watts` no catálogo), ou `null`. A fonte precisa atingir as duas; abaixo só desta, a avaliação é
  `insufficient` com `code: "psu_below_gpu_recommendation"`;
- `power_data_complete` e `missing_component_ids`: dados críticos ausentes;
- `estimates`: por componente, `watts`, `basis` (`published` ou
  `model_estimate`) e `source`.

Allowances de modelo: placa-mãe 30 W, cada RAM 5 W, cada armazenamento 5 W,
cooler 5 W, gabinete/ventoinhas 5 W e outros 5 W. CPU e GPU não têm allowance
padrão. O cooler da caixa conta como um cooler: aparece em `estimates` com `component_type: "cooler"` e o
`component_id` da CPU. Sem valor publicado de CPU ou GPU, a adequação fica `unknown`, salvo se o limite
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
- `stale_price`: preço fora da janela de freshness; `component_ids` lista os
  componentes.
- `unavailable_offer`: a oferta estava indisponível na última observação
  (`in_stock: false`); `component_ids` lista os componentes.
- `availability_unknown`: o estoque não foi registrado (`in_stock` ausente);
  `component_ids` lista os componentes. Desconhecido nunca conta como disponível.
- `incomparable_price`: há preço apenas em outra moeda; não houve conversão.
- `spec_conflict`: um componente selecionado tem divergência de especificação
  registrada.
- `not_recommended`: fallback genérico quando nenhum outro motivo se aplica.

`explanation` resume as contagens e o primeiro candidato na ordem determinística
quando `configs` está vazio. Se houver recomendações, `explanation` é `null`;
os candidatos excluídos, se houver, continuam em `review_candidates` com seus
motivos.

### Freshness

A freshness é medida contra o **tempo atual**, não contra `updated_at` do catálogo. As janelas são
configuráveis por `MONTADOR_PRICE_FRESH_DAYS` (padrão `7`) e `MONTADOR_PRICE_MAX_AGE_DAYS` (padrão `30`):

- `fresh` (até 7 dias): recomendável normalmente, sem aviso;
- `aging` (acima de 7 até 30 dias): continua recomendável em `configs`, com `price_notice` no formato
  `"Preço visto em DD/MM, confira na loja"` (horário de Brasília, UTC−3) e os componentes listados em
  `aging_price_component_ids`;
- `stale` (acima de 30 dias, ou data no futuro): não entra em `configs`, mas permanece visível em
  `review_candidates` com `stale_price`.

Cada oferta em `prices` expõe `freshness`, cada componente em destaque expõe `price_freshness` e cada
configuração expõe `price_freshness` (o pior estado entre as peças selecionadas),
`oldest_price_observed_at`, `price_notice` e `aging_price_component_ids`.

### Formato de `cpu_support`

O que a placa-mãe diz do processador da montagem; `null` quando não há dado. `min_bios` é a versão mínima da BIOS, e a
interface precisa mostrá-la: com uma versão anterior, o PC pode não ligar. `bios_unlisted` é `true` quando a fonte aceita
o processador, mas não publica a partir de qual BIOS; aí a interface manda perguntar ao vendedor. Os dois nunca vêm
juntos. `source` é `manufacturer` ou `store`.

### Formato de `gpu_length_unverified`

`null` sem placa de vídeo ou com o comprimento conferido (regra `gpu_case`). Quando falta a medida da placa ou a do
gabinete, é `{"max_length_mm": 260}`, com o limite do gabinete, ou `{"max_length_mm": null}`. Não rebaixa a montagem para
revisão, porque muitas lojas não publicam o comprimento; em troca, a interface precisa mostrar o aviso.

### `gpu_outpaces_cpu`

`true` quando a placa de vídeo está mais de 4 níveis acima do processador (`docs/DESEMPENHO.md`), como em `mount/check`.
Não muda `recommendation_status`: o PC funciona, mas parte do que a placa custa não vira desempenho. A interface precisa
mostrar o aviso. `false` sem placa de vídeo ou sem a classificação de uma das duas peças.

### Formato de `included_cooler`

Só em processadores: `null` quando o cooler precisa ser comprado. Vale o que a página do produto diz, porque há loja que
vende sem cooler um processador que o fabricante lista com ele.

```json
{
  "name": "Intel Laminar RM1",
  "height_mm": 47,
  "source_url": "https://loja.exemplo/processador",
  "height_source_url": "https://fabricante.exemplo/cooler",
  "checked_at": "2026-12-22"
}
```

`source_url` é a página que diz que o cooler vem na caixa; `height_source_url`, a origem da altura.

### Formato de `pair_of`

Só em memórias: `null` em uma peça comum; em um par, o id do pente de que o item são **dois iguais, do mesmo anúncio**. No
arquivo do catálogo o par é só `{"id": "...", "pair_of": "id do pente"}`, listado depois dele. O resto é calculado:

- a ficha é a do pente, com `capacity_gb` em dobro e `modules: "2"`;
- cada oferta do pente vira uma oferta do par, com o id terminado em `-x2`, o dobro do preço (e do PIX) e o mesmo link;
- oferta importada fica de fora, porque o imposto dos dois juntos não é o dobro do imposto de um.

A interface precisa avisar que são 2 unidades, do mesmo anúncio, na mesma compra, e não pode prometer dual channel: isso
depende dos encaixes usados e da placa-mãe.

### Formato de `kit`

Um kit são peças vendidas juntas, num anúncio só: sempre um processador e uma placa-mãe, com memória e cooler opcionais. A
montagem traz `kit` quando comprar o kit sai mais barato que comprar as mesmas peças avulsas, e `null` nos outros casos:

```json
{
  "id": "kit-exemplo",
  "name": "Processador X, placa Y e cooler",
  "component_ids": ["cpu-x", "mb-y", "cooler-z"],
  "risks": ["O anúncio não diz o tamanho da placa-mãe. Pergunte ao vendedor antes de comprar."],
  "risk_summary": "tamanho da placa-mãe não informado",
  "offer": { "id": "kit-exemplo-loja", "price_cents": 42910, "...": "campos de uma oferta" }
}
```

`risk_summary` diz os mesmos riscos em até 80 caracteres, para onde o preço aparece sem espaço para todos (`null` sem risco). Ele
não substitui `risks`. O catálogo com risco sem resumo é recusado.

O total soma `offer` uma vez, no lugar das peças de `component_ids`. O catálogo (`GET /api/v1/catalog/components`) devolve todos em
`kits`, com `prices` e `price_id`, e cada componente traz `kit_ids`. Peça sem oferta avulsa só entra pelo kit.

Vir no mesmo anúncio não confirma nada: valem as mesmas verificações. O arquivo do catálogo pode dizer em `accepts` quais delas
podem ficar `unknown` sem tirar a montagem das recomendadas: só `cpu_beta_bios_only`, `missing_case_form_factor_data` e
`missing_cooler_height_data`, e só com o risco escrito em `risks`. Nesse caso:

- `recommendation_status` pode ser `recommended` com `compatibility: "unknown"`, e a verificação continua `unknown`;
- a interface **precisa mostrar todos os `risks` antes do total** e não pode dizer que a montagem está confirmada;
- uma incompatibilidade comprovada nunca é aceita;
- com `store_sold_only: true`, kit com `risks` não entra, nem quando é a própria loja que vende.

Em `picks`, uma opção de kit com risco traz `without_risk`: `component_ids` e `total_price_cents` da montagem confirmada mais barata
que não perde em processador, RAM, SSD nem placa de vídeo. Ela pode passar do orçamento. É `null` nas outras opções e quando não há
nenhuma.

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

`rule` pode ser `cpu_motherboard`, `ram`, `cooler`, `case`, `cooler_case`, `gpu` ou `gpu_case`. PSU não é
uma verificação de compatibilidade de componente: sua adequação fica em
`psu_assessment`. Os campos `reason` e `code` são diagnósticos; não substituem o
status.

## Regras de compatibilidade

- CPU × motherboard: primeiro compara o socket quando ambos existem ou, sem ele,
  a plataforma quando as duas são conhecidas. Diferença é `incompatible`.
  Encaixar não confirma: quem confirma é o `cpu_support` da placa, a lista de
  processadores que ela aceita, com fonte e data.
  - `supported` é `confirmed` (`cpu_supported`; `cpu_supported_min_bios`
    quando a fonte exige uma versão da BIOS; `cpu_supported_bios_unlisted`
    quando ela aceita o processador, mas não publica a versão);
  - `beta_bios_only` é `unknown` (`cpu_beta_bios_only`), então não é recomendado;
  - `not_listed` é `incompatible` (`cpu_not_listed`);
  - processador ausente da lista é `unknown` (`missing_cpu_support_data`).
- RAM × motherboard: compara `ram_type`/`memory_type` quando ambos existem
  (case-insensitive). Verifica `ram_slots`/`memory_slots` quando presentes, somando
  `modules` de cada memória (1 quando ausente). Com mais de um pente e sem o número de
  encaixes da placa, retorna `unknown` (`missing_memory_slots`).
  Para módulos `ecc_type: "registered"`/RDIMM, exige suporte explícito
  `ecc_support` na motherboard; sem esse dado, retorna `unknown`. Se a placa
  documentar que não suporta ECC registrada, retorna `incompatible`.
- PSU: não é uma checagem de compatibilidade de componente. A adequação usa
  `psu-v2` (valores publicados de CPU/GPU, allowances documentadas, margem de
  30%, mínimo pedido pelo fabricante da placa de vídeo e comparação com a potência nominal). Se o limite inferior conhecido já
  exceder a fonte, a montagem é rejeitada como `psu_insufficient`; se faltar
  consumo crítico, a adequação fica `unknown` sem inventar TDP.
- GPU: exigida quando a CPU não documenta gráficos integrados. A interface deve
  ser PCI Express documentada; ausência do dado é `unknown` e interface não PCI
  Express é `incompatible`. A GPU é selecionada antes dos demais laços e entra no
  total e no `id`.
- Cooler × CPU: sockets normalizados; ausência de dados é `unknown`. Quando ambos
  publicam TDP/capacidade térmica, capacidade abaixo do TDP da CPU é
  `incompatible`. O cooler da caixa serve na própria CPU: `confirmed` (`cooler_included`).
- Gabinete × placa-mãe: form factors normalizados com hierarquia ATX > Micro-ATX
  > Mini-ITX. Um gabinete ATX aceita placas menores; o inverso não é presumido.
- Cooler × gabinete (`cooler_case`): `height_mm` do cooler não pode passar de
  `max_cooler_height_mm` do gabinete, inclusive o da caixa da CPU. Sem uma das medidas, `unknown`.
- Placa de vídeo × gabinete (`gpu_case`): `length_mm` da placa não pode passar de `max_gpu_length_mm` do gabinete. A regra
  só aparece com as duas medidas; sem uma delas, vale o aviso `gpu_length_unverified`.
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
moeda desconhecida, campos extras, tipos incorretos ou `must_use_existing`/`owned_component_ids` com ID
inexistente, repetido, categoria repetida (contando as duas listas), peça fora da montagem ou mesmo ID nas duas listas.

## POST /api/v1/mount/check

Avalia as peças escolhidas à mão com as mesmas regras do motor, mesmo com a montagem incompleta. Não gera
combinações nem completa a montagem. Preço só aparece em `config`, e não muda a avaliação.

Request:

```json
{ "component_ids": ["cpu1", "mb1"], "owned_component_ids": [] }
```

`component_ids` tem de 1 a 8 IDs do catálogo, no máximo um por categoria. `owned_component_ids` é opcional e diz quais
delas a pessoa já tem: todas precisam estar em `component_ids`. `store_sold_only` e `pay_with_pix` (opcionais, padrão `false`) valem como em `recommend`; `pay_with_pix` soma `config`
pelo preço no PIX. Campos desconhecidos são rejeitados.

Response `200`:

```json
{
  "compatibility": "confirmed",
  "compatibility_checks": [
    { "rule": "cpu_motherboard", "status": "confirmed", "reason": "cpu is in the board support list", "code": "cpu_supported" }
  ],
  "config": null,
  "cpu_support": { "cpu_id": "cpu1", "status": "supported", "min_bios": null, "bios_unlisted": false, "source": "manufacturer", "source_url": "https://fabricante.exemplo/lista-de-cpus", "checked_at": "2026-12-22" },
  "gpu_length_unverified": null,
  "gpu_outpaces_cpu": false,
  "missing_component_types": ["ram", "storage", "cooler", "case", "psu"],
  "psu_assessment": null,
  "spec_conflict_component_ids": []
}
```

- `compatibility_checks`: mesmo formato de `recommend`, só com as regras cujas peças estão presentes. Aqui
  `incompatible` aparece, em vez de ser descartado, para a pessoa saber o que trocar.
- `compatibility`: resumo das verificações feitas. Uma `incompatible` prevalece sobre `unknown`, que prevalece sobre
  `confirmed`. É `null` quando nenhuma verificação foi possível. Com peças faltando, `confirmed` vale só para os pares
  presentes.
- `config`: a montagem com exatamente estas peças, no formato de `recommend`, com o total do que falta comprar. É `null`
  se falta peça ou se alguma é incompatível. Como não há orçamento no pedido, `financial_status` nunca é `over_budget`.
- `gpu_outpaces_cpu`: `true` quando a placa de vídeo está mais de 4 níveis acima do processador (`docs/DESEMPENHO.md`).
  Não é incompatibilidade nem muda `compatibility`: a interface avisa que parte do preço da placa não vira desempenho.
  É `false` se falta uma das duas ou a classificação de alguma.
- `missing_component_types`: o que falta para uma montagem completa. `gpu` só entra quando há uma CPU que não
  documenta gráficos integrados, e `cooler` não entra quando a CPU traz um na caixa.
- `psu_assessment`: mesmo formato de `recommend`. É `null` até a montagem estar completa, salvo se a fonte já for
  `insufficient`: uma peça a mais só acrescenta carga.
- Para uma montagem completa, `compatibility_checks` e `psu_assessment` são iguais aos de `recommend`
  (`backend/tests/bench_check.rs`).

Lista vazia, com mais de 8 itens, com ID fora do catálogo, com categoria repetida ou com peça que a pessoa já tem fora de
`component_ids`: `422 VALIDATION_ERROR`, com o
motivo em texto em `details`.

## POST /api/v1/mount/options

Diz quais peças de uma categoria combinam com as da bancada, pelas mesmas regras de `/mount/check`. Avalia cada peça do
catálogo no lugar da que estiver na bancada. Não olha preço, estoque nem orçamento.

Request:

```json
{ "component_ids": ["mb1", "case1"], "component_type": "cpu" }
```

`component_ids` tem até 8 IDs, no máximo um por categoria, e pode ser vazia. `component_type` é uma categoria de montagem.

Response `200`:

```json
{
  "component_type": "cpu",
  "options": [
    { "component_id": "cpu1", "fit": "confirmed", "missing_component_types": ["ram", "storage", "psu"], "problems": [] },
    {
      "component_id": "cpu2",
      "fit": "incompatible",
      "missing_component_types": ["ram", "storage", "cooler", "psu"],
      "problems": [
        { "rule": "cpu_motherboard", "status": "incompatible", "reason": "socket mismatch", "code": "socket_mismatch" }
      ]
    }
  ]
}
```

- `fit`: resumo das regras que comparam esta peça com outra da bancada. É `null` quando não há o que comparar, como num
  SSD ou com a bancada vazia. Um problema entre duas outras peças não aparece aqui.
- `missing_component_types`: o que ainda faltaria escolher com esta peça no lugar da atual. Um processador sem cooler na
  caixa, por exemplo, pede um.
- `problems`: as verificações da peça que não foram confirmadas. A fonte aparece com `rule: "psu"` quando não dá conta das
  peças presentes.
- A lista vem na ordem do catálogo e traz todas as peças da categoria.

Erros: os mesmos de `/mount/check`, e `component_type` fora da montagem.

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

## Limites de carga

- `POST /api/v1/mount/recommend` executa no máximo `MONTADOR_MAX_CONCURRENT_SEARCHES` buscas ao mesmo tempo (padrão 4),
  com fila de 8 pedidos por busca e espera de até 10 s. Acima disso, responde `503` com `error_code` `SERVICE_BUSY` e
  `Retry-After: 5`. Pedidos inválidos são recusados antes de entrar na fila; catálogo e saúde não passam pelo limite.
- O Nginx limita a recomendação a 2 pedidos por segundo por cliente, com rajada de 10. Acima disso, responde `429` com
  `error_code` `RATE_LIMITED`, no formato de erro abaixo.

## Limites de transporte

- Corpo de `recommend` acima de 1 MiB: `413 PAYLOAD_TOO_LARGE`.
- Corpo de `recommend` não recebido em 30 s: `408 HTTP_408`.
- JSON com mais de 1.000 níveis de aninhamento: `400 BAD_REQUEST`.
- Corpo sem `Content-Type` JSON (`application/json` ou `application/*+json`) não é interpretado:
  `422 VALIDATION_ERROR`.
- Surrogato isolado em um texto JSON (`"\ud800"`) vira U+FFFD. Em bytes UTF-8 ou UTF-16/32, é `400 BAD_REQUEST`.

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

Em `VALIDATION_ERROR`, `details` é um texto com a lista de erros em JSON, no formato do Pydantic. Esse formato veio do
primeiro backend, em Python, e continua fazendo parte do contrato. `backend/tests/golden.rs` o confere com respostas
capturadas daquele backend, em `backend/tests/fixtures/`. Esses arquivos não são mais gerados: se o contrato mudar de
propósito, corrija à mão só os casos afetados.

## Manter o OpenAPI

`backend/assets/openapi.json` é servido como está, sem ser gerado do código. Toda mudança de contrato precisa atualizar
esse arquivo à mão, junto com este documento.

## Catálogo e dados

O formato do arquivo, o procedimento de atualização, as fontes verificadas e as
limitações do snapshot estão em `README.md` e em `data/catalog.json`. O arquivo
é validado no startup; preços são inteiros em centavos, com URL exata do
anúncio, loja, moeda, `observed_at` com timezone e fonte técnica em `notes`.
Divergências de especificação ficam em `spec_conflicts`. Não há atualização
automática de preços, scraping contínuo, banco de dados, afiliados automáticos
ou promessa de prontidão comercial.
