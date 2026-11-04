# Contrato da API

Base local: `http://127.0.0.1:8080`

O contrato usa JSON UTF-8. Valores desconhecidos são representados por `null`
ou omitidos quando o campo é opcional; eles nunca são convertidos em uma
confirmação inventada.

## Endpoints

| Método | Path | Situação |
| --- | --- | --- |
| GET | `/health` | Implementado |
| GET | `/api/v1/catalog/components` | Implementado; lê o arquivo ou o banco (ver "Fonte do catálogo") |
| GET | `/api/v1/catalog/components/{component_id}/price-history` | Implementado (M3); exige o banco |
| POST | `/api/v1/mount/recommend` | Implementado |
| POST | `/api/v1/mount/compare` | `501 NOT_IMPLEMENTED` |

## Fonte do catálogo

A mesma API serve o catálogo de uma de duas fontes, conforme a configuração:

- **Arquivo** (sem `DATABASE_URL`): `data/catalog.json`, carregado na subida. É a produção atual.
- **Banco** (com `DATABASE_URL`, M3): o catálogo publicado no PostgreSQL. A API o mantém em memória e só recarrega
  quando a revisão do catálogo muda. Com tráfego, confere a revisão a cada 60 s (`MONTADOR_DB_REFRESH_SECONDS`): uma
  mudança gravada no banco aparece nas respostas em até esse intervalo, sem reiniciar. Sem tráfego, não consulta o
  banco. Cada resposta usa um único instantâneo do catálogo: nunca mistura dois estados.

No modo banco, **só ofertas publicadas** (`active`) aparecem em `prices` e chegam ao motor. Oferta suspensa (preço
suspeito, loja suspensa), aguardando validação ou fora do catálogo fica de fora: ela nunca aparece como válida nem como
disponível. A validade pelo tempo e o estoque continuam como abaixo: uma oferta publicada pode estar vencida ou
esgotada, e o motor a trata como tal. A situação de cada oferta aparece no histórico de preços.

`catalog_version` (aditivo) identifica a revisão servida em `/health`, no catálogo, na recomendação e no histórico. É
`null` no modo arquivo. Se mudar entre duas páginas da recomendação, a paginação deve recomeçar.

Se o banco cair, a API segue com o último catálogo carregado, e a validade dos preços continua sendo julgada pelo
relógio. Se o banco nunca respondeu desde a subida, o catálogo fica `unavailable`: a API não recorre ao arquivo, que
poderia contradizer o que o banco já suspendeu.

## GET /health

Responde se a aplicação tem produto para servir, e não só se o processo está vivo.

```json
{
  "status": "ok",
  "catalog_state": "loaded",
  "prices": {
    "state": "current",
    "total": 37,
    "stale": 0,
    "expiring_soon": 0,
    "unavailable": 5,
    "availability_unknown": 0,
    "max_age_days": 7,
    "oldest_observed_at": "2026-10-25T17:52:00Z"
  },
  "source": "database",
  "catalog_version": 8,
  "database": {
    "state": "ready",
    "last_refresh_at": "2026-11-03T02:55:17.240084Z",
    "refresh_seconds": 60
  }
}
```

| HTTP | `status` | Quando | Motivo |
| --- | --- | --- | --- |
| `200` | `ok` | Catálogo carregado e nenhum preço vencido | |
| `200` | `degraded` | Catálogo carregado, com preço vencido ou sem nenhum preço; ou, no modo banco, a última verificação do banco falhou | O catálogo segue navegável; reiniciar não resolve, quem monitora precisa agir |
| `503` | `unavailable` | Catálogo ausente ou vazio (`catalog_state`); no modo banco, também antes da primeira carga | Sem produto a servir: a plataforma não deve considerar o serviço saudável |

Campos aditivos de M3: `source` (`file` ou `database`), `catalog_version` (revisão servida; `null` no modo arquivo e
antes da primeira carga) e `database` (`null` no modo arquivo). `database.state` é `starting` (ainda não respondeu),
`ready`, `unavailable` (a última verificação falhou; o último catálogo continua no ar) ou `schema_outdated` (o banco não
tem as migrações deste binário e não é lido). **`/health` nunca consulta o banco**: responde do que está em memória,
para o health check da plataforma não manter o banco acordado. Nenhum campo expõe endereço, usuário ou mensagem
interna do banco.

Um arquivo de catálogo inválido impede o início do processo, então não chega a esse estado.

`prices.state`: `current`, `expiring` (algum preço vence em até 2 dias), `stale` (algum vencido) ou `none` (sem preços).
`prices.max_age_days` é a validade dos preços de coleta manual: 7 dias (decisão C-02, ver "Freshness").
Um preço com data de observação no futuro conta como vencido. Para alertar, monitore `"state":"current"`.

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

Cada componente expõe também os preços:

- `prices`: todos os registros de preço do componente, na ordem do catálogo, com
  `component_id`, `store`, `price_cents`, `currency`, `last_updated_iso8601`
  (instante da última verificação), `source`, `url`, `in_stock` (`null` =
  desconhecido), `note` e `origin`;
- `price_cents`, `price_currency`, `price_store`, `price_source`, `price_url`,
  `price_updated_at`, `price_in_stock`, `price_note` e `price_origin`: o preço
  em destaque, que é o primeiro em BRL ou, sem BRL, o primeiro registrado. É o
  mesmo preço que o motor soma. Todos `null` quando não há preço; dentro de uma
  configuração, os componentes vêm sem preço.

`origin` (e `price_origin`) diz como o preço foi obtido:

- `"manual"`: uma pessoa conferiu a oferta na página da loja. É a exceção
  temporária autorizada pela decisão C-02 (02/11/2026), que exige mostrar a
  origem e a data da última verificação. Vale 7 dias;
- `"api"` e `"feed"` (aditivos, M4): lidos de API ou feed oficial da loja pelo
  worker de coleta (RF-32, RF-34). Valem 6 horas desde a última verificação
  aceita (RF-02). **Nenhuma fonte oficial está ativa:** hoje todas as ofertas
  são `"manual"`;
- `null`: origem não informada, nunca presumida.

O endpoint não tem paginação. O catálogo versionado possui 163 componentes e 37
preços, 26 da KaBuM! e 11 da Amazon Brasil, todos com `origin: "manual"`. O
teste de integração confere a integridade referencial e a origem.

A resposta traz também `catalog_version` (aditivo; ver "Fonte do catálogo").

## GET /api/v1/catalog/components/{component_id}/price-history

Histórico público de preços de um componente, sem conta (RF-23), para o gráfico (RF-20, RF-24 a RF-30). Vale para
componente ativo e para descontinuado (RF-22). Exige o modo banco.

Query params:

- `period`: `7d`, `30d` (padrão, RF-25), `90d` ou `all` (RF-26);
- `currency`: `BRL` (padrão), `USD` ou `EUR`. Só entram ofertas na moeda pedida; nada é convertido nem somado entre
  moedas.

Outros parâmetros são ignorados. Valor inválido: `422 VALIDATION_ERROR`.

Response `200`:

```json
{
  "component_id": "cpu-intel-xeon-e5-2650-v4",
  "component_status": "active",
  "currency": "BRL",
  "period": "all",
  "from": null,
  "to": "2026-11-03T02:55:21.744129Z",
  "lowest_price_cents": 64999,
  "lowest_price_at": "2026-11-02T12:00:00Z",
  "highest_price_cents": 69999,
  "highest_price_at": "2026-11-01T13:45:17Z",
  "lowest_series": [
    { "at": "2026-11-01T13:45:17Z", "price_cents": 69999 },
    { "at": "2026-11-02T12:00:00Z", "price_cents": 64999 },
    { "at": "2026-11-03T02:55:21.744129Z", "price_cents": 64999 }
  ],
  "offers": [
    {
      "store": "KaBuM!",
      "url": "https://www.kabum.com.br/produto/998284/...",
      "status": "active",
      "status_reason": null,
      "last_verified_at": "2026-11-02T12:00:00Z",
      "points": [
        { "at": "2026-11-01T13:45:17Z", "price_cents": 69999 },
        { "at": "2026-11-02T12:00:00Z", "price_cents": 64999 },
        { "at": "2026-11-03T02:55:21.744129Z", "price_cents": 64999 }
      ]
    }
  ],
  "catalog_version": 8
}
```

Regras das séries:

- O histórico guarda um ponto só quando o preço muda (RF-27) e, num mesmo dia civil de `America/Sao_Paulo`, só o
  primeiro e o último preço (RF-28, P-04). Todas as mudanças ficam também nos eventos do banco.
- `price_cents: null` interrompe a linha: oferta esgotada (RF-29) ou fora do catálogo. A linha recomeça no preço de
  retorno (RF-30). Estoque desconhecido não interrompe a linha e continua desconhecido.
- Preço suspeito nunca entra na linha; só entra quando confirmado (P-03).
- Cada linha termina onde o dado termina: em `to` (agora), se a oferta está ativa e dentro da validade; senão, na
  última verificação aceita (`last_verified_at`). Nada é estendido além do que foi verificado.
- No início do período, a linha começa no preço que estava em vigor em `from`, se havia dado verificado.
- `lowest_series` é o menor preço entre as ofertas com linha em cada instante: a linha principal do gráfico (P-03).
  `lowest_price_cents` e `highest_price_cents` são o menor e o maior valor dela no período, com o primeiro instante em
  que ocorreram; `null` sem dado no período.
- `offers` traz cada oferta do componente na moeda pedida, inclusive as que saíram do catálogo, com a situação
  efetiva: `active`, `pending_validation` (a loja voltou depois de suspensa e a oferta aguarda verificação),
  `suspended` ou `removed`. `status_reason`: `store_suspended`, `suspect_price`, `store_recovering` ou `withdrawn`.

O histórico de um componente fica em memória enquanto a revisão do catálogo não muda: visitas repetidas não voltam ao
banco.

Erros: `404 NOT_FOUND` ("Componente não encontrado.") para id que o catálogo nunca teve; `422 VALIDATION_ERROR`
para `period` ou `currency` inválidos; `503 HISTORY_UNAVAILABLE` no modo arquivo, antes da primeira carga do banco ou
quando o banco não responde e o histórico não está em memória. Só `GET`.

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

A busca avalia até 50.000 combinações, em duas passagens (correção mínima
autorizada em C-12). A primeira só combina peças recomendáveis: preço atual na
moeda pedida, estoque confirmado e sem conflito de especificação. Assim, o limite
nunca deixa de fora, pela posição no arquivo, uma CPU ou GPU que poderia ser
recomendada. A segunda percorre o restante na ordem do arquivo, para
`review_candidates`. Sem atingir o limite, o resultado é o mesmo de uma
enumeração única. A resposta `200` ainda não informa se o limite foi atingido; isso
só aparece em `NO_CONFIG_MATCH` (`limite_atingido`). Expor o corte numa resposta
`200` muda o contrato e fica para M11.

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
- nenhum conflito de especificação (`spec_conflict_component_ids` vazio);
- nenhuma oferta esgotada na última verificação (`unavailable_component_ids` vazio);
- nenhuma oferta sem estoque informado (`availability_unknown_component_ids`
  vazio): desconhecido nunca conta como disponível.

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
uma configuração recomendada, mais `review_reasons`. A lista é paginada, em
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

A freshness é medida contra o **tempo atual**, não contra `updated_at` do
catálogo, e depende da origem do preço. Coleta manual e origem não informada
valem **7 dias** desde a verificação (`Catalog.max_price_age_days`; decisão
C-02 de 02/11/2026: dado vencido não participa das recomendações). API e feed
oficiais valem **6 horas** (RF-02). Um catálogo antigo não faz preços antigos
parecerem atuais, e uma verificação com data futura conta como vencida. Preço
desatualizado não entra em `configs`, mas permanece visível em
`review_candidates` com `stale_price`. `max_price_age_days` (no catálogo e em
`/health`) continua sendo a validade da coleta manual. Hoje todos os preços
são de coleta manual.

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
  Express é `incompatible`. Toda GPU do catálogo é combinada com a CPU, não só a
  primeira do arquivo, e entra no total e no `id`.
- Cooler × CPU: sockets normalizados; ausência de dados é `unknown`. Quando ambos
  publicam TDP/capacidade térmica, capacidade abaixo do TDP da CPU é
  `incompatible`.
- Gabinete × placa-mãe: form factors normalizados com hierarquia ATX > Micro-ATX
  > Mini-ITX. Um gabinete ATX aceita placas menores; o inverso não é presumido.
- `incompatible` nunca aparece em `configs` nem em `review_candidates`; gera uma
  rejeição interna. Dados ausentes rebaixam para revisão, não viram
  incompatibilidade.

A resposta `200` traz também `catalog_version` (aditivo), a revisão do catálogo usado na busca.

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
- `BAD_REQUEST`
- `PAYLOAD_TOO_LARGE`
- `SERVICE_BUSY`
- `RATE_LIMITED` (Nginx)
- `HISTORY_UNAVAILABLE`
- `HTTP_<status>` para outros erros HTTP encaminhados pelo framework.

## Catálogo e dados

O formato do arquivo, o procedimento de atualização, as fontes verificadas e as
limitações do snapshot estão em `README.md` e em `data/catalog.json`. O arquivo
é validado no startup; preços são inteiros em centavos, com URL exata do
anúncio, loja, moeda, `observed_at` com timezone e fonte técnica em `notes`.
Divergências de especificação ficam em `spec_conflicts`. Não há atualização
automática de preços, scraping, afiliados automáticos ou promessa de prontidão
comercial. No modo banco, a coleta manual entra por `montae-db import-catalog`,
que aplica as regras do ciclo de vida (preço suspeito, indisponibilidade,
histórico) e publica sem novo deploy; `export-catalog` devolve o catálogo
publicado no formato do arquivo. A produção atual ainda serve o arquivo.
