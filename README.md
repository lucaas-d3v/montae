# Montador PC (backend)

Backend em Rust para montagem e recomendação de PCs, com axum.

O histórico das migrações (Zig → Python → Rust) e os desvios conscientes do contrato estão em
`docs/HISTORY.md`.

## Requisitos

- Rust 1.88 ou superior (validado com 1.97.1)

## Instalação

```bash
make install-back     # backend Rust
```

## Catálogo local

O catálogo real fica em `data/catalog.json` e é carregado no startup. Ele é um
snapshot versionável, não um banco de dados e não é atualizado automaticamente.

O catálogo ativo contém **49 componentes e 50 preços**, observados em
**2026-12-20T15:37–15:47Z**. Só entra no catálogo ativo a peça que tem preço; CPU
e placa-mãe precisam ainda de plataforma conhecida.

| Categoria | Componentes | Plataformas |
| --- | --- | --- |
| Processadores | 6 | 3 Xeon LGA2011-3, 1 AM4, 2 AM5 |
| Placas-mãe | 11 | 8 X99, 2 AM4, 1 AM5 |
| Módulos de memória | 9 | 8 DDR4, 1 DDR5 |
| SSDs | 8 | — |
| Fontes | 5 | — |
| Placas de vídeo | 4 | — |
| Coolers | 3 | — |
| Gabinetes | 3 | — |

Todos os preços são do mercado brasileiro, em BRL: 40 registros do KaBuM! e 10 da
Amazon Brasil; 41 estavam em estoque na observação. O preço regular/principal
exibido é o valor usado no total; valor à vista/PIX, vendedor, campanha
promocional e disponibilidade ficam na nota do registro de preço. Cada registro
tem `id` estável, URL exata, loja, `observed_at` e fonte. Não há links de afiliado
preenchidos; a saída para a loja passa por `GET /r/{price_id}`, que conta o clique
sem dado pessoal e redireciona (ver `docs/AFFILIATES.md`).

Os outros 127 componentes (sem preço, ou com plataforma desconhecida) estão em
`data/catalog-archive.json`, no mesmo formato e validado pelo mesmo loader nos
testes, mas **nunca carregado em produção**. Para reativar uma peça, mova o
componente para `data/catalog.json` junto com um preço verificado. O que falta
para ampliar o catálogo está em `docs/CATALOG_TODO.md`.

As especificações técnicas vêm da página de produto observada. Para os
processadores, TDP, socket, suporte a memória e gráficos integrados vêm da ficha
oficial da Intel (ARK) ou da AMD; o consumo das GPUs novas vem da AMD ou da
NVIDIA. A URL da fonte técnica está em `notes`. O cooler registra os
sockets suportados e a capacidade térmica em `cooling_capacity_watts`; o
gabinete registra os form factors aceitos; a GPU registra a interface PCI Express.
Quando uma página diverge entre título, especificações
e FAQ, a divergência é registrada em `spec_conflicts` e a configuração não é
recomendada; o motor não escolhe silenciosamente a versão mais conveniente.

O caminho pode ser substituído por variável de ambiente:

```bash
MONTADOR_CATALOG_PATH=/caminho/para/catalog.json make run-b
```

Comportamento de carregamento:

- arquivo ausente: a aplicação inicia com `catalog.state = "unavailable"` e uma
  explicação; o endpoint de catálogo não falha;
- arquivo vazio válido: `catalog.state = "empty"`;
- arquivo existente mas inválido: o processo encerra com `CatalogLoadError` e código 1, em vez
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

### Frescor dos preços

O motor compara a data de observação do preço com o **tempo atual**, não com o
`updated_at` do arquivo:

- até 30 dias: `fresh`;
- de 31 a 90 dias: `aging` — a configuração pode ser recomendada, mas a resposta e a
  interface mostram "Preço visto em DD/MM/AAAA — confira na loja";
- acima de 90 dias: `stale` — a configuração vai para `review_candidates` com o
  motivo `stale_price`.

As janelas são configuráveis por `MONTADOR_PRICE_FRESH_DAYS` e
`MONTADOR_PRICE_MAX_AGE_DAYS`. Um arquivo antigo não transforma preço antigo em
preço atual.

## Testes e verificação estática

```bash
make test       # cargo test
make lint       # cargo fmt --check, cargo clippy -D warnings e lint do frontend
```

A suíte cobre domínio, compatibilidade, adequação de PSU, carregamento estrito do catálogo, estados
financeiros, conflitos de especificação, paginação, geração, ranking, endpoints, CORS, limites de
transporte e o catálogo real. `backend/tests/fixtures/` guarda respostas capturadas do antigo backend Python;
são dados estáticos, não regeneráveis (ver `docs/HISTORY.md`).

## Executar a API

```bash
make run-b                # desenvolvimento
make build-b              # binário em backend/target/release/montador-backend
```

| Variável | Padrão | Função |
| --- | --- | --- |
| `MONTADOR_CATALOG_PATH` | `data/catalog.json` da árvore de código | Arquivo de catálogo |
| `MONTADOR_HOST` | `127.0.0.1` | Endereço de escuta |
| `MONTADOR_PORT` | `8080` | Porta de escuta; tem precedência sobre `PORT` |
| `PORT` | não definida | Porta definida pela plataforma de implantação |
| `MONTADOR_CORS_ORIGINS` | vazia | Origens adicionais, exatas e separadas por vírgula; as locais valem sempre |
| `MONTADOR_PRICE_FRESH_DAYS` | `30` | Até esta idade, em dias, o preço é `fresh` |
| `MONTADOR_PRICE_MAX_AGE_DAYS` | `90` | Acima desta idade o preço é `stale` e não é recomendado |
| `RUST_LOG` | `info` | Nível de log |

Implantação no Render: `docs/DEPLOY_RENDER.md`. API e frontend em containers, com Docker Compose:
`docs/DEPLOY_DOCKER.md`.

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
backend/
    src/main.rs             # inicialização e encerramento
    src/config.rs           # variáveis de ambiente
    src/api/                # roteamento, CORS, validação, DTOs e erros
    src/domain/             # modelos independentes de HTTP
    src/catalog/            # catálogo em memória e carregador JSON estrito
    src/compatibility/      # regras de CPU/MB, RAM/ECC, cooler, gabinete, GPU e PSU
    src/mounting/           # geração, estados financeiros e ranking
    src/py/                 # semântica do Python exposta pelo contrato
    assets/                 # OpenAPI e páginas de documentação
    tests/                  # testes de domínio, motor, HTTP e fixtures douradas
data/
    catalog.json            # snapshot real, versionável
docs/
    API_CONTRACT.md
    HISTORY.md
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

Com o catálogo ativo e o instante da observação (todos os preços `fresh`), o
produto completo tem **107.760 combinações** compatíveis. Cada consulta avalia
até 50.000, começando pelas peças que podem ser recomendadas e que cabem no
orçamento (ver "Busca e limite de combinações" em `docs/API_CONTRACT.md`):

- **Até R$ 3.500,00: nenhuma recomendação.** A montagem mais barata custa
  R$ 2.693,90, mas usa peças indisponíveis quando o preço foi observado. Com
  todas as peças em estoque, a mais barata custa **R$ 3.513,46**. Memória e
  placas de vídeo estão caras no snapshot de dezembro de 2026, e várias das
  opções mais baratas (RX 550, memórias e SSDs SGMAX, fontes MSI A600DN e
  Gigabyte P650G) estavam esgotadas.
- **R$ 4.000,00: 208 configurações recomendadas.**
- **R$ 5.000,00: 1.278 configurações recomendadas.**
- **R$ 10.000,00: 3.960 configurações recomendadas.**

Em todos esses orçamentos a busca atinge o limite (`limit_reached: true`), mas
as recomendadas são as mesmas de uma busca sem limite: a primeira passada só tem
peças recomendáveis e termina antes dele. Todas as seis CPUs aparecem no
resultado.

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
  mais de 90 dias não são recomendados; entre 31 e 90 dias são recomendados com aviso.
- O snapshot usa duas lojas (KaBuM! e Amazon Brasil). Pichau, Mercado Livre,
  Magalu e Shopee bloquearam ou não permitiram verificação automatizada de preço;
  a limitação foi registrada e nenhuma proteção foi contornada.
- A Intel ARK recusou algumas requisições diretas com HTTP 403; as URLs oficiais
  usadas como fonte técnica estão registradas em `notes`, junto com os valores
  publicados.
- O catálogo não tem endpoint de preços individuais nesta etapa; os registros
  completos, incluindo URL, loja, `observed_at` e nota, estão em
  `data/catalog.json`.
- Não há persistência, histórico, integração com lojas nem scraping contínuo.
- `in_stock: false` no preço selecionado tira a montagem das recomendadas
  (motivo `out_of_stock`), mas não é usado para escolher entre lojas do mesmo
  componente: vale o primeiro preço em BRL (B8 em `docs/BACKLOG.md`).
- A compatibilidade ainda não valida dimensões físicas de GPU/cooler, altura de
  RAM, canais de memória, interfaces de armazenamento nem potência de pico
  transitória.
- `must_use_existing` aceita uma peça por categoria: não há montagem com dois
  módulos de RAM diferentes nem com dois armazenamentos.
- `POST /api/v1/mount/compare` continua retornando `501 NOT_IMPLEMENTED`
  porque não existe armazenamento de configurações nesta etapa.
- `prefer_lower_price=false` mantém o mesmo desempate por preço; não altera os
  critérios de elegibilidade.
- Testes verdes não significam prontidão comercial; o catálogo, os preços e as
  estimativas de consumo precisam ser revisados antes de uso real.
