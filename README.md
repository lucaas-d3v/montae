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

O snapshot atual contém **35 componentes e 35 preços**, observados em
**2026-10-25T16:47–20:00Z**:

- 3 processadores;
- 8 placas-mãe;
- 7 módulos de memória;
- 8 SSDs;
- 6 fontes;
- 1 placa de vídeo;
- 1 cooler;
- 1 gabinete.

Todos os preços são do mercado brasileiro, em BRL: 24 registros do marketplace
KaBuM! e 11 da Amazon Brasil. O preço regular/principal exibido é o valor usado
no total; valor à vista/PIX, vendedor do marketplace, disponibilidade e tributos
de importação ficam na nota do registro de preço. Cada registro tem URL exata,
loja, `observed_at` e fonte. Não há links de afiliado inventados.

As especificações técnicas vêm da página de produto observada. Para os
processadores, TDP, socket, suporte a memória e ausência de gráficos integrados
vêm da ficha oficial da Intel ARK, cuja URL está em `notes`. O cooler registra os
sockets suportados e a capacidade térmica em `cooling_capacity_watts`; o
gabinete registra os form factors aceitos; a GPU registra a interface PCI Express.
Quando uma página diverge entre título, especificações
e FAQ, a divergência é registrada em `spec_conflicts` e a configuração não é
recomendada; o motor não escolhe silenciosamente a versão mais conveniente.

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
  "updated_at": "2026-10-25T20:00:00Z",
  "components": [
    {
      "id": "cpu-exemplo",
      "component_type": "cpu",
      "name": "Processador de exemplo",
      "brand": "Fabricante",
      "platform": "intel_xeon_lga2011_3",
      "socket": "LGA2011-3",
      "specs": { "tdp_watts": "105" },
      "notes": "Informação conforme a página do produto.",
      "spec_conflicts": []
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
- registre em `spec_conflicts` qualquer divergência entre título, descrição,
  especificações e FAQ da mesma página, sem escolher uma versão silenciosamente;
- para ECC registrada, use `ecc_type: "registered"` no módulo e só marque
  `ecc_support` na placa quando o suporte estiver explícito;
- para consumo, use `power_draw_watts`, `tdp_watts` ou `consumption_watts`;
  quando a página não publicar consumo, não invente um valor — deixe o campo
  ausente;
- para gráficos integrados, registre `integrated_graphics` como `"yes"` ou
  `"no"` somente quando a especificação for explícita; nome ou marketing do
  produto não são usados como prova;
- no cooler, use `cooling_capacity_watts` para a capacidade térmica (não é
  consumo elétrico) e liste os sockets documentados;
- no gabinete, registre `form_factor` com os form factors de placa aceitos;
  na GPU, registre a interface PCI Express documentada;
- indique em `notes` a origem técnica verificável (por exemplo, URL da ficha da
  Intel ARK ou página do produto);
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
python -m pip check
```

Os testes HTTP usam o `TestClient` do FastAPI. A suíte cobre domínio,
compatibilidade, adequação de PSU, carregamento estrito do catálogo, estados
financeiros, conflitos de especificação, paginação, geração, ranking, endpoints
e o catálogo real embarcado.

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
    compatibility/          # regras de CPU/MB, RAM/ECC, cooler, gabinete, GPU e PSU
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

## Estados independentes e critérios de recomendação

O resultado não reduz tudo a "compatível/incompatível". Cada configuração expõe
estados separados:

- `compatibility`: compatibilidade dos componentes (CPU × placa-mãe,
  RAM × placa-mãe, cooler × CPU, gabinete × placa-mãe e GPU);
- `psu_adequacy` e `psu_assessment`: adequação da fonte, independente da
  compatibilidade dos componentes. Quando a suficiência é estabelecida apenas pelo modelo de estimativa (valores publicados e allowances com margem de 30%), o estado é `adequate_by_model`; não é representado como `confirmed`. `unknown` indica dados essenciais ausentes e `insufficient` indica evidências que sustentam insuficiência.
- `financial_status`: orçamento e preços;
- `recommendation_status`: `recommended` ou `review`.

Toda configuração gerada é um PC completo: CPU, placa-mãe, RAM, armazenamento,
cooler, gabinete, fonte e, quando a CPU não comprova gráficos integrados, uma GPU
discreta com interface PCI Express documentada. Um caminho de vídeo desconhecido
não é aceito: sem GPU utilizável no catálogo, a geração é rejeitada com
`missing_required:gpu`. O `id` da configuração concatena os IDs de todos os
componentes selecionados, na ordem CPU, placa-mãe, RAM, armazenamento, GPU (quando
presente), cooler, gabinete e fonte.

Uma configuração entra em `configs` somente quando **todos** os critérios são
verdadeiros: compatibilidade confirmada, adequação da fonte classificada como
`adequate_by_model` ou `confirmed`, preço conhecido e atual na moeda solicitada,
total dentro do orçamento, nenhum preço incomparável e nenhum conflito de
especificação. Caso contrário, ela aparece em `review_candidates` com motivos
específicos. Uma fonte `unknown` ou `insufficient` nunca é promovida a
recomendada por omissão de dados.

Ausência de consumo publicado para placa-mãe, RAM ou SSD **não apaga** uma
compatibilidade de socket/memória já confirmada. Ela apenas torna a adequação da
PSU `unknown`, com a lista exata dos componentes sem dados. Uma incompatibilidade
comprovada é rejeitada internamente; uma fonte comprovadamente insuficiente é
rejeitada como `psu_insufficient`, distinta de `incompatible`.

`configs` e `review_candidates` são paginados de forma independente por
`config_page`, `config_page_size`, `review_page` e `review_page_size`. O padrão é
20 itens por página e o máximo é 100; cada lista traz `page`, `page_size`,
`total`, `total_pages`, `has_next` e `next_page`.

## Metodologia de potência (`psu-v1`)

A adequação da fonte usa uma regra documentada, não uma medição:

1. CPU e GPU contribuem com o valor publicado em
   `power_draw_watts`/`tdp_watts`/`consumption_watts`. Para os Xeons do catálogo,
   o TDP vem da ficha oficial da Intel ARK.
2. Placa-mãe, RAM, armazenamento, cooler, gabinete/ventoinhas e outros usam
   allowances fixas de **30 W**, **5 W por módulo**, **5 W por unidade**,
   **5 W**, **5 W** e **5 W**, respectivamente. São estimativas de modelo
   explicitamente rotuladas como `model_estimate`, não especificações do
   produto. `cooling_capacity_watts` do cooler é capacidade de dissipação
   térmica e não é interpretada como consumo elétrico.
3. Soma-se a estimativa e aplica-se **30% de margem de segurança**, arredondada
   para cima. O valor é comparado com a potência **nominal** da fonte; não há
   conversão de eficiência nem invenção de picos transitórios.
4. Se faltar potência publicada de CPU ou GPU, a adequação fica `unknown`, a
   menos que o limite inferior já conhecido, com margem, exceda a fonte — nesse
   caso é `insufficient`.
5. A resposta separa `published_watts`, `allowance_watts`, `subtotal_watts`,
   `safety_margin_watts` e `required_watts`, e cada componente traz `basis` e
   `source` em `psu_assessment.estimates`.
6. Um resultado positivo do modelo é `adequate_by_model`, nunca `confirmed`.
   `confirmed` fica reservado para evidência direta do consumo ou do
   comportamento elétrico da fonte, que a versão atual do `psu-v1` não coleta.

## Resultado com o catálogo real

Com os 35 componentes e 35 preços deste snapshot, existem **8.064 combinações**
geradas (3 CPUs × 8 placas-mãe × 7 RAMs × 8 SSDs × 6 fontes × 1 GPU × 1 cooler ×
1 gabinete). Com a janela de freshness de 30 dias:

- **R$ 1.000,00 e R$ 2.000,00: nenhuma recomendação confirmada.** As 8.064
  configurações ficam acima do orçamento. A configuração mais barata gerada custa
  **R$ 2.676,57** e inclui GPU, cooler e gabinete. O bloqueio é o piso de preços
  verificados, não falta de dados de potência. Para recomendar nesses orçamentos
  seria necessário um anúncio verificado mais barato ou aceitar explicitamente
  peças usadas/kit; nada disso é inventado pelo motor.
- **R$ 2.800,00: 7 configurações recomendadas** (8.057 em revisão).
- **R$ 3.000,00: 87 configurações recomendadas** (7.977 em revisão).

Essas contagens são determinísticas para este snapshot e esta data de
observação. Elas diminuem quando os preços envelhecem além da janela de
freshness, e não devem ser tratadas como promessa permanente.

## Regras de compatibilidade

- CPU × motherboard: socket exato quando ambos existem; plataforma como
  fallback quando ambas são conhecidas; caso contrário, `unknown`.
- RAM × motherboard: tipo de memória; slots quando a motherboard informa
  `ram_slots`/`memory_slots`; ECC registrada só é confirmada quando a placa
  documenta suporte explícito. Sem esse dado, a compatibilidade é `unknown`.
- GPU: exigida quando a CPU não documenta gráficos integrados (`yes` é a única
  confirmação aceita). A placa precisa documentar interface PCI Express; sem
  esse dado a verificação fica `unknown`, e uma interface não PCI Express é
  `incompatible`.
- Cooler: compara tokens normalizados de socket do cooler com o socket da CPU;
  dados ausentes ficam `unknown`. Quando CPU e cooler publicam TDP/capacidade,
  uma capacidade térmica abaixo do TDP da CPU é `incompatible`.
- Gabinete × placa-mãe: compara form factors normalizados com uma hierarquia de
  tamanho (ATX > Micro-ATX > Mini-ITX); um gabinete ATX aceita placas menores,
  o inverso não é presumido. Dados ausentes ficam `unknown`.
- PSU: avaliada separadamente pela metodologia `psu-v1` acima.
- `incompatible` nunca aparece em `configs` nem em `review_candidates`; gera uma
  rejeição interna. Dados ausentes não viram incompatibilidade: rebaixam a
  configuração para revisão.

## Limitações atuais

- O catálogo é um snapshot manual, não atualizado automaticamente. Preços com
  mais de 30 dias não são recomendados.
- O snapshot usa duas lojas (KaBuM! e Amazon Brasil). Pichau, Mercado Livre,
  Magalu e Shopee bloquearam ou não permitiram verificação automatizada de preço;
  a limitação foi registrada e nenhuma proteção foi contornada.
- A Intel ARK recusou algumas requisições diretas com HTTP 403; as URLs oficiais
  usadas como fonte técnica estão registradas em `notes`, junto com os valores
  publicados.
- O catálogo não tem endpoint de preços individuais nesta etapa; os registros
  completos, incluindo URL, loja, `observed_at` e nota, estão em
  `data/catalog.json`.
- Não há persistência, histórico, integração com lojas, scraping contínuo,
  afiliados automáticos ou frontend.
- `in_stock` é registrado, mas não é usado para escolher entre preços.
- A compatibilidade ainda não valida dimensões físicas de GPU/cooler, altura de
  RAM, canais de memória, interfaces de armazenamento nem potência de pico
  transitória.
- `must_use_existing` é aceito no contrato, mas ainda não é suportado; valores
  não vazios retornam `422 UNSUPPORTED_OPTION`.
- `POST /api/v1/mount/compare` continua retornando `501 NOT_IMPLEMENTED`
  porque não existe armazenamento de configurações nesta etapa.
- `prefer_lower_price=false` mantém o mesmo desempate por preço; não altera os
  critérios de elegibilidade.
- Testes verdes não significam prontidão comercial; o catálogo, os preços e as
  estimativas de consumo precisam ser revisados antes de uso real.
