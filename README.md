# Montador PC (backend)

Backend em Rust para montagem e recomendação de PCs, com axum.

Requisitos oficiais: `docs/PRODUCT_SPEC.md`. Arquitetura e fases: `docs/ARCHITECTURE.md` e
`docs/IMPLEMENTATION_PLAN.md`.

O backend Python em `app/` está **congelado desde M1** (02/11/2026): é só referência histórica, não recebe as regras
novas e não é mais caminho de reversão. Consulte `docs/MIGRATION_RUST.md`.

## Requisitos

- Rust 1.94 ou superior (validado com 1.97.1); o crate do banco usa sqlx 0.9
- Docker, para o PostgreSQL de desenvolvimento (`make db-up`) e para validar a imagem do Render
- sqlx-cli 0.9.0 só para atualizar `backend/.sqlx` (`make db-prepare`)
- Python só para o backend congelado em `app/`; o binário não depende de Python

## Instalação

```bash
make install-back     # backend Rust
make install-py       # opcional: backend Python de referência
```

## Catálogo local

O catálogo real fica em `data/catalog.json` e é carregado no startup. Ele é um
snapshot versionável e não é atualizado automaticamente. Com `DATABASE_URL`, a API lê o catálogo publicado do
PostgreSQL em vez do arquivo (M3): a coleta entra por `make db-import`, que grava o histórico de preços, e chega à API
sem reiniciar. Para rodar assim localmente: `make db-up db-import run-b-db`. A produção ainda serve o arquivo; operação
do banco em `docs/db/OPERACAO_BANCO.md`.

O worker de coleta (`make worker-run`, M4) processa as lojas uma por vez a partir de uma fila no PostgreSQL. **Nenhuma
fonte oficial está autorizada**, então ele não coleta nada: `docs/process/WORKER.md` e
`docs/fontes/FONTES_E_AFILIADOS.md`.

O snapshot atual contém **163 componentes e 37 preços**. Os 26 preços da KaBuM! foram observados em
**2026-11-01**, e os 11 da Amazon Brasil, em **2026-10-25**. Cada preço é de um componente diferente, então 126
componentes estão sem preço:

| Categoria | Componentes | Com preço |
| --- | --- | --- |
| Processadores | 106 | 3 |
| SSDs | 14 | 8 |
| Placas-mãe | 13 | 8 |
| Módulos de memória | 12 | 7 |
| Fontes | 8 | 6 |
| Gabinetes | 4 | 2 |
| Placas de vídeo | 4 | 2 |
| Coolers | 2 | 1 |

Todos os preços são do mercado brasileiro, em BRL. O preço regular/principal exibido é o valor usado
no total; valor à vista/PIX, vendedor do marketplace e tributos de importação ficam na nota do registro de preço.
Cada registro tem URL exata, loja, `observed_at` (data da verificação), fonte, estoque observado e `origin`. Todos
são `"origin": "manual"`: preços de coleta manual, exceção temporária autorizada pela decisão C-02. Não há links de
afiliado inventados.
A rotina de atualização está em `docs/process/ATUALIZACAO_PRECOS.md`; `make check-prices` confere idade e estoque.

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

### Freshness e preços desatualizados

O motor compara a data de observação do preço com o **tempo atual**, não com o
`updated_at` do arquivo. Preço de coleta manual vale 7 dias desde a verificação (C-02). Preços
mais antigos, ou com data no futuro, continuam visíveis em `review_candidates` com o motivo
`stale_price`, mas não entram em `configs` como recomendação. Ofertas indisponíveis ou
sem estoque registrado também ficam em revisão, com `unavailable_offer` ou
`availability_unknown`.

`GET /health` informa o estado dos preços e `make check-prices` lista o que venceu, o que
vence em até 2 dias e o que está sem estoque.

Se o arquivo for antigo, a aplicação continua funcionando e explica que os
preços precisam ser revisados; ela não transforma preço antigo em preço atual.

## Testes e verificação estática

```bash
make test       # cargo test do workspace, menos os testes do banco
make lint       # cargo fmt --check, cargo clippy -D warnings e lint do frontend
make db-up      # PostgreSQL 17 local, em Docker (porta 55432)
make db-test    # testes do banco, do worker e da API lendo o banco: esquema, ciclo de vida, histórico, fila
make db-drill   # ensaio de backup e restauração: todas as tabelas, linha a linha
make test-f     # Vitest
make test-e2e   # Playwright contra o backend Rust real, com relógio de referência
tools/smoke-render-image.sh  # imagem do Render: nginx, /health e limite 429
```

O CI (`.github/workflows/ci.yml`) roda os mesmos passos, com um PostgreSQL de serviço e a conferência de
`backend/.sqlx` por `cargo sqlx prepare --check`. Os E2E fixam o relógio do backend (feature `e2e-clock`, só de teste)
e do navegador no `updated_at` do catálogo, para o resultado não depender da data do teste.

A suíte cobre domínio, compatibilidade, adequação de PSU, carregamento estrito do catálogo, estados
financeiros, conflitos de especificação, paginação, geração, ranking, endpoints, CORS, limites de
transporte e o catálogo real. `backend/tests/fixtures/` guarda respostas capturadas do backend Python,
regeneráveis com `make fixtures`.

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
| `MONTADOR_MAX_CONCURRENT_SEARCHES` | `4` | Buscas de recomendação simultâneas; o excedente espera em fila curta ou recebe 503 |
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
backend/                    # Cargo workspace
    Cargo.toml              # workspace + pacote da API (binário montador-backend)
    src/main.rs             # inicialização e encerramento
    src/config.rs           # variáveis de ambiente
    src/clock.rs            # relógio da API (fixo só no binário de E2E)
    src/api/                # roteamento, CORS, validação, DTOs e erros
    crates/core/            # montae-core: domínio, catálogo, compatibilidade e motor, sem HTTP nem banco
        src/catalog/writer.rs   # escrita no formato de data/catalog.json
    crates/db/              # montae-db: PostgreSQL (sqlx), migrações, import/export, sonda
        migrations/         # esquema versionado
    .sqlx/                  # consultas verificadas, para compilar sem banco
    assets/                 # OpenAPI e páginas de documentação
    tests/                  # testes de domínio, motor, HTTP e fixtures douradas
data/
    catalog.json            # snapshot real, versionável
tools/
    smoke-render-image.sh   # validação da imagem do Render
    db/                     # backup, restauração e ensaio
    compare_backends.py     # comparação com o Python congelado (histórico)
docs/
    PRODUCT_SPEC.md, ARCHITECTURE.md, IMPLEMENTATION_PLAN.md
    API_CONTRACT.md, DEPLOY_RENDER.md, db/PROVEDOR_BANCO.md
app/, tests/                # backend Python congelado em M1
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

Medido em 2026-11-01, com o limite atual de 50.000 combinações:

- **Até R$ 2.900,00: nenhuma recomendação.** O motor só chega à primeira CPU do arquivo,
  e as peças mais baratas alcançadas somam **R$ 2.989,98**.
- **R$ 3.000,00: 2 configurações recomendadas**, a partir de R$ 2.989,98.
- **R$ 5.000,00 ou mais: 360 configurações recomendadas.** A primeira é a mesma de R$ 3.000,00.

Essas contagens mudam a cada coleta e não são promessa permanente. A comparação de
configurações por objetivo depende da fase dois de `docs/ROADMAP.md`.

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
  mais de 7 dias não são recomendados.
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
- Vale a primeira oferta de cada componente, mesmo que outra tenha estoque; a multiplicidade de ofertas é da fase um de
  `docs/ROADMAP.md`.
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
