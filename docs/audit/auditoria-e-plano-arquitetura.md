# Montaê — Auditoria técnica e plano da nova arquitetura

**Data:** 01/11/2026 · **Base:** commit `a59bd82` + working tree não commitado (Fase Zero) · **Branch:** `master`
**Status:** proposta aguardando revisão. Nenhum código, dado, contrato ou deploy foi alterado. Este arquivo é a única mudança no repositório.

**Marcações:** **[M]** medido nesta auditoria · **[C]** lido no código · **[D]** dito por documento do repositório, não reproduzido · **[E]** fonte externa · **[NC]** não confirmado.

> **Atualização de 01/11/2026:** a especificação foi recebida depois desta auditoria e está em `docs/PRODUCT_SPEC.md`. As seções 1 e 2 (testes, estado atual, defeitos A-nn) continuam válidas. **As seções 3 a 7 foram superadas** por `docs/PRODUCT_SPEC.md`, `docs/ARCHITECTURE.md` e `docs/IMPLEMENTATION_PLAN.md`. As mudanças estão na seção 1 de `ARCHITECTURE.md`.

## 0. Limitação principal: a especificação não foi recebida

O pedido cita uma "especificação funcional definida em nossa conversa", mas ela não veio na mensagem, e não há `PRODUCT_SPEC.md` nem documento equivalente no repositório.

Os requisitos da seção 3 foram reconstruídos de duas fontes: o texto do pedido (**P**) e `docs/ROADMAP.md`, seção indicada (**R**). **A seção 3 precisa ser reconferida contra a especificação real.** Nada aqui foi inventado para preencher a lacuna; requisitos que só existam na especificação ainda não foram avaliados.

## 1. Resultados reais dos testes

| Verificação | Resultado | Observação |
| --- | --- | --- |
| `cargo test --offline` | **234 aprovados, 0 falhas** | 11 binários de teste |
| `cargo fmt --check`, `cargo clippy -D warnings` | Aprovados | |
| Vitest | **263 aprovados** em 20 arquivos | |
| `oxlint` | Aprovado | |
| `npm run test:e2e` (inclui `tsc -b` e build) | **90 aprovados, 2 ignorados**, 0 falhas | Ignorados: comparação e paginação (`e2e/flows.spec.ts:77` e `:97`). R$ 3.000 só gera 2 recomendações. Ou seja, **esses dois fluxos não têm cobertura E2E hoje** |
| `pytest` (Python de referência) | **192 aprovados, 1 falha** | `test_real_catalog.py:47` exige `in_stock is True` em todos os preços. O catálogo novo tem 5 esgotados. O teste está defasado; o Python não é mais um espelho do catálogo |
| `make compare` | 4.217 casos, **0 divergências inesperadas** | 306 desvios conhecidos |

**Não executados:** `docker build`/`compose` (daemon desligado), `nginx -t` (nginx ausente), `cargo audit` (ferramenta ausente), testes contra PostgreSQL (não instalado), carga no Render. Não há CI: a pasta `.github` não existe.

**Produção:** `GET /health` responde `{"status":"ok"}`, formato antigo. Confirma **[M]** que a Fase Zero não foi publicada. `montae.site` segue sem resolução.

## 2. Estado real do projeto

### Arquitetura atual

```text
Render Free (1 container: Dockerfile.render)
 ├─ nginx :10000  estáticos React + rate limit 2 r/s + proxy
 └─ montador-backend (axum) 127.0.0.1:8081
     └─ Arc<Catalog> imutável, lido de data/catalog.json embutido na imagem

Sem banco, sem worker, sem fila, sem CI, sem notificação, sem admin, sem autenticação.
Único estado no navegador: bancada em localStorage (montae.build).
Atualizar um preço exige editar o JSON à mão, testar e publicar nova imagem.
```

### Endpoints reais (`backend/src/api/app.rs:60-72`)

| Rota | Método | Comportamento | Consumidor |
| --- | --- | --- | --- |
| `/health` | GET | 503 sem catálogo; 200 `degraded` com preços vencidos; `ok` nos demais casos, **inclusive com zero recomendações possíveis** | Rodapé, Render |
| `/api/v1/catalog/components` | GET | Catálogo inteiro, sem paginação (143 KB em disco) | `catalogStore.ts:37`; filtros no navegador |
| `/api/v1/mount/recommend` | POST | Busca limitada, paginada; 422 `NO_CONFIG_MATCH`, 422 `UNSUPPORTED_OPTION`, 503 `SERVICE_BUSY` | `useRecommend.ts` |
| `/api/v1/mount/compare` | POST | Sempre 501 | Nenhum |
| `/openapi.json`, `/docs`, `/redoc`, `/docs/oauth2-redirect` | GET/HEAD | Estáticos | Humanos |

### Catálogo medido **[M]**

| Categoria | Componentes | Com preço | Em estoque | Observação |
| --- | --- | --- | --- | --- |
| CPU | 106 | 3 | 3 | **Todas as 3 são Xeon LGA2011-3.** 58 CPUs com `platform: unknown` |
| Placa-mãe | 13 | 8 | 8 | 8 X99, 4 AM4, 1 LGA1200 |
| RAM | 12 | 7 | 6 | |
| Armazenamento | 14 | 8 | 6 | |
| Fonte | 8 | 6 | 6 | |
| Cooler | 2 | 1 | 1 | Ponto único de falha |
| Gabinete | 4 | 2 | 1 | Ponto único de falha |
| GPU | 4 | 2 | 1 | Ponto único de falha |
| **Total** | **163** | **37** | **32** | 26 KaBuM!, 11 Amazon, **0 componentes com mais de uma oferta**, 0 links de afiliado |

Outros dados: 11 ofertas da Amazon passaram de 7 dias hoje; `mb-asus-prime-b550m-a-wifi` tem socket AM4 e plataforma `amd_am5`; 23 componentes têm a frase "produto comercial verificável", dos quais 19 apontam para outro produto e 1 para outra variante **[D]** (B8).

### O motor medido **[M]**

| Orçamento | Recomendadas | Em revisão | Soma | CPUs nas recomendadas | GPUs nas recomendadas | Tempo local |
| --- | --- | --- | --- | --- | --- | --- |
| R$ 1.000 | 0 | 50.000 | **50.000** | — | — | 41 ms |
| R$ 3.000 | 2 | 49.998 | **50.000** | 1 | 1 | 27 ms |
| R$ 3.500 | 75 | 49.925 | **50.000** | 1 | 1 | 39 ms |
| R$ 5.000 | 360 | 49.640 | **50.000** | 1 | 1 | 46 ms |
| R$ 50.000 | 360 | 49.640 | **50.000** | 1 (`e5-2650-v4`) | 1 (`pcyes-rx550`) | 41 ms |

**Todas as consultas batem no teto de 50.000, e a busca nunca sai da primeira CPU do arquivo.** Com R$ 50.000, as 360 recomendadas (de R$ 2.989,98 a R$ 4.877,74) usam a mesma CPU e a mesma GPU de entrada. As outras 2 CPUs com preço nunca são avaliadas.

O espaço total é de 14.816.256 combinações sem contar GPU. Só com peças em estoque, cai para **5.184**, ou 0,035%. O teto corta o espaço errado: gasta o orçamento de busca em peças sem preço, que nunca podem ser recomendadas.

### Defeitos comprovados no motor e no domínio

| Id | Defeito | Evidência | Efeito |
| --- | --- | --- | --- |
| A-01 | Só a primeira GPU é considerada | `generator.rs:305` `gpus.first()` | GPU esgotada no topo do arquivo zera o site |
| A-02 | Teto corta por ordem do arquivo | `generator.rs:376-380` + medição | CPU e GPU decididas pela posição |
| A-03 | Truncamento silencioso em resposta 200 | `limit_reached` só em `NO_CONFIG_MATCH` (`recommend.rs:100`); não existe em `MountRecommendResponse` | Usuário não sabe que a busca parou |
| A-04 | CPU com iGPU nunca recebe GPU dedicada | `generator.rs:300-302` | Build gamer em plataforma Intel/AMD comum será impossível. **Invisível hoje** porque só há Xeon com preço; bloqueia o catálogo generalista |
| A-05 | O preço é o do **primeiro** registro, não o da melhor oferta válida | `catalog/mod.rs:208-211` | Com várias ofertas, uma esgotada ou vencida no topo esconde uma válida logo abaixo. Latente: hoje 0 componentes têm mais de uma |
| A-06 | Validade de 30 dias contra regra aprovada de 7 | `catalog/mod.rs:15`; `ROADMAP.md:436`; reproduzido em `phase-zero-readiness.md` F-01 | Oferta com 8 dias é recomendada |
| A-07 | Busca sem limite real de trabalho | `generator.rs:326-345`: rejeições dão `continue` sem incrementar `combos`, e cada uma faz `rejected.push` em `Vec` sem limite | Com catálogo maior, CPU e memória crescem sem o teto proteger. **[C]**, não medido em catálogo grande |
| A-08 | `/health` diz `ok` com zero recomendações possíveis | `app.rs:216-224`; F-04 de `phase-zero-readiness.md` | Sem alarme quando o produto para |
| A-09 | Bancada mostra peça esgotada como normal | `BuildPanel.tsx:71-76` só trata preço vencido | Quebra o critério de disponibilidade |
| A-10 | Oferta sem vendedor, condição e tipo de vendedor estruturados | `domain/price.rs:32-47`; o vendedor está em texto livre em `note` | Impede regras e a tela de compra |
| A-11 | Regras não usam dados que já existem | `compatibility/rules.rs`: não existe regra para armazenamento × `m2_slots`/`sata_ports`; `memory_types` da CPU não é lido; sem conector de fonte, comprimento de GPU ou altura de cooler | NVMe em placa sem M.2 pode sair `confirmed` |
| A-12 | Socket igual vale como `confirmed` | `rules.rs:57-59` | Sem chipset nem BIOS. Em AM4 e LGA1700 isso é falso positivo; socket igual vence até plataforma divergente |
| A-13 | Uma única RAM e um único armazenamento | `generator.rs:659-660` | Sem kits, dual channel ou 2 discos |
| A-14 | Catálogo só muda com novo deploy | `app.rs:43`, `Dockerfile.render` | Impede autonomia |
| A-15 | Catálogo sem paginação no servidor | `app.rs:192`, `filters.ts` | Com milhares de itens, o download inicial ficará em megabytes (estimativa: 5.000 itens ≈ 4,5 MB sem compressão) |

### O que já é sólido e deve ser preservado

- Compatibilidade, adequação da fonte e situação financeira são estados separados (`build.rs:15-41`). Desconhecido não vira confirmado (`build.rs:80`).
- Preço ausente não vale zero (`generator.rs:425`). Moedas não se misturam (`price.rs:20-23`). Dinheiro em centavos inteiros.
- Ordem determinística com `id` como desempate (`ranking.rs`).
- Limite de concorrência (`limits.rs`) e validação de carga do catálogo com falha no início (`main.rs:39-41`).
- `search_at` é puro e recebe o relógio: excelente base para testes de propriedade.
- 234 + 263 + 90 testes passando.

### Documentação que não reflete o código

| Documento | Problema |
| --- | --- |
| `docs/API_CONTRACT.md:119` | Diz 35 componentes; são 163. Fonte da verdade desatualizada |
| `docs/DEPLOY_RENDER.md` | Descreve Web Service + Static Site com `Dockerfile`; `render.yaml` usa um único serviço com `Dockerfile.render` |
| `AGENTS.md:40` | Veta alterar o backend, contrariando o roadmap |
| `docs/process/ATUALIZACAO_PRECOS.md:3` | "Responsável: a definir"; a revisão da Fase Zero registra Lucas |
| `docs/process/ATUALIZACAO_PRECOS.md:48` | Recomenda monitor externo no `/health`, que pode conflitar com o Render (seção 5, X-05) |

## 3. Confronto com os requisitos

Legenda: ✅ correto · 🟡 parcial · ⛔ não implementado · 🔧 implementado, precisa de correção · 🌐 depende de serviço externo ou infraestrutura.

| Id | Requisito | Origem | Situação | Evidência |
| --- | --- | --- | --- | --- |
| Q-01 | Catálogo atualizado sem intervenção | P | ⛔ | Runbook manual, deploy para mudar |
| Q-02 | PostgreSQL | P | ⛔ | Zero ocorrências de `sqlx` e `postgres` em `backend/src` |
| Q-03 | Worker independente de coleta | P | ⛔ 🌐 | Não existe; hospedagem na seção 4 |
| Q-04 | Fila persistente | P | ⛔ | Não existe |
| Q-05 | Integrações oficiais com fornecedores | P, R 6 | ⛔ 🌐 | 0 integrações; seção 4.3 |
| Q-06 | Histórico de preços | P | ⛔ | Só diffs do JSON no Git |
| Q-07 | Notificações | P | ⛔ 🌐 | Nenhuma |
| Q-08 | Observabilidade | P | 🟡 | Logs de acesso e `/health`; sem métricas nem alerta; A-08 |
| Q-09 | Recuperação automática | P | 🟡 | `render-start.sh` encerra o container se um processo cai; panic capturado. Nada para dados ou coleta |
| Q-10 | Operação com administração mínima | P | ⛔ | Tudo manual; não há tela nem fila de revisão |
| Q-11 | Componente separado da oferta, N ofertas | R 3.3 | 🔧 | Estrutura existe; A-05 e A-10 |
| Q-12 | Campos comerciais (vendedor, condição, tipo, importação) | R 3.3 | ⛔ | A-10 |
| Q-13 | Normalização para múltiplas plataformas | R 3.2 | 🟡 | Modelo genérico; specs em texto; A-11; dado inconsistente |
| Q-14 | Cobertura Intel, AMD e Xeon com preço | R 3.4 | ⛔ 🌐 | Só Xeon tem preço |
| Q-15 | Fontes de dados verdadeiras | R 3.2 | 🔧 | B8: 20 de 23 links errados **[D]** |
| Q-16 | Nenhuma recomendação com preço vencido (7 dias) | R 10 | 🔧 | A-06 |
| Q-17 | Nenhuma oferta indisponível como disponível | R 2 | 🟡 | Motor ✅ (`build.rs:89-90`); bancada falha (A-09) |
| Q-18 | Estados separados de compatibilidade e finanças | R 4.3 | ✅ | `build.rs`, testes de domínio e gerador |
| Q-19 | Disponibilidade como estado próprio | R 4.3 | 🟡 | Listas por componente, sem estado agregado na configuração |
| Q-20 | Preço ausente nunca vira zero | R 4 | ✅ | `generator.rs:425`, testes |
| Q-21 | Considerar todas as CPUs e GPUs elegíveis | R 4.1 | 🔧 | A-01, A-02 |
| Q-22 | Sem truncamento silencioso | R 4.2 | 🔧 | A-03 |
| Q-23 | Busca otimizada igual à exaustiva | R 4.2 | 🟡 | `search_equivalence.rs` compara busca × materialização, não poda × exaustiva |
| Q-24 | Ranking determinístico | R 4.4 | ✅ | `ranking.rs`, `search_equivalence.rs` |
| Q-25 | Ranking por objetivo do usuário | R 4.4 | ⛔ 🌐 | Só preço crescente; exige benchmark rastreável, sem fonte definida |
| Q-26 | Diversidade (Pareto) | R 4.5 | ⛔ | 360 variações da mesma CPU e GPU |
| Q-27 | Orçamento mínimo calculado no backend | R 4.6 | 🔧 | Sugestão no frontend (`configHelpers.ts`) não leva a recomendação (F-06) |
| Q-28 | Orçamento maior revela opções superiores | R 4 | ⛔ | R$ 5.000 e R$ 50.000 dão a mesma lista |
| Q-29 | Avaliar peças escolhidas à mão | Backlog B2 | ⛔ | 422 `UNSUPPORTED_OPTION` |
| Q-30 | Comparação no servidor | Contrato | ⛔ | 501; o frontend compara localmente |
| Q-31 | Proteção de carga | R 2 | 🟡 | Limitador testado localmente; nginx nunca executado (F-03) |
| Q-32 | `/health` detecta catálogo ausente ou inválido | R 2 | ✅ | `app.rs:216`, `tests/operations.rs` |
| Q-33 | Link afiliado + neutralidade do ranking | R 6 | ⛔ 🌐 | `affiliate_url` só é carregado; não há teste de neutralidade |
| Q-34 | Eventos e funil | R 6.4 | ⛔ | Nenhum |
| Q-35 | Páginas institucionais | R 6.3 | 🟡 | Só `/como-funciona` |
| Q-36 | Lista de compra, vendedor, frete | R 5 | ⛔ | Zero ocorrências de "frete" em `frontend/src`; link dentro de dois painéis |
| Q-37 | Domínio próprio | R 2 | 🌐 | Sem resolução hoje |
| Q-38 | Hospedagem gratuita viável | P | 🌐 | Seção 4 |

**Totais (38):** 4 corretos, 8 parciais, 6 a corrigir, 18 não implementados (6 deles também dependem de serviço externo) e 2 que dependem só de serviço externo ou infraestrutura.

## 4. Arquitetura proposta

### 4.1 Princípio central

**O motor continua sem acessar banco.** A API serve um snapshot imutável em memória, gerado no formato do `catalog.json` atual e trocado atomicamente. O PostgreSQL é a fonte operacional; o snapshot é o que o usuário vê.

Por quê:

1. Reaproveita `loader.rs`, a validação e todos os testes.
2. Latência e memória não passam a depender do banco.
3. Neon suspenso, lento ou fora do ar não derruba o site.
4. Economiza cota de computação do banco, que é o recurso gratuito mais escasso.
5. Dado ruim é barrado antes de publicar, e o rollback é apontar para a versão anterior.

```text
 Fontes autorizadas                     Agendador (acorda o worker)
 (feed Awin, API aprovada,              GitHub Actions cron / VPS / cron pago
  importação do operador)                        │
        │                                        ▼
        │                          ┌── montae-worker (one-shot) ───────┐
        └─────────────────────────►│ Adapter → Normaliza → Mapeia      │
                                   │ → Grava oferta/histórico          │
                                   │ → Portão de qualidade             │
                                   │ → Publica snapshot                │
                                   └──────┬───────────────────────────┘
                                          ▼
 ┌────────────────── PostgreSQL ─────────────────────────────────────┐
 │ sources · components · listings · offers · price_observations     │
 │ jobs · collection_runs · review_queue · catalog_snapshots         │
 │ notification_outbox · click_events                                │
 └──────┬──────────────────────────────┬────────────────────────────┘
        │ snapshot + versão             │ outbox
        ▼                               ▼
 montae-api (Render)            Telegram / e-mail (ops)
  ArcSwap<Catalog> ─ motor puro ─ HTTP   ▲
  fallback: data/catalog.json            │
        ▲                     Vigia externo (dead-man's switch)
        │
 React/Vite + nginx (mesma imagem)
```

### 4.2 Decisões de componentes

| Componente | Decisão | Motivo | Alternativa rejeitada |
| --- | --- | --- | --- |
| Código | Cargo workspace: `core` (domínio, compatibilidade, motor), `api`, `worker`, `db` | Worker não carrega axum; API não carrega adapters | Repositório separado: duplicaria o domínio |
| Acesso ao banco | `sqlx` com `postgres`, `macros`, `migrate` e TLS rustls. `.sqlx` versionado e `cargo sqlx prepare --check` no CI **[E]** | Queries checadas sem banco no build | ORM: sem necessidade demonstrada |
| Fila | Tabela `jobs` no próprio PostgreSQL, com `FOR UPDATE SKIP LOCKED` **[E]** | Sem novo serviço; a documentação do PostgreSQL cita o caso de tabela tipo fila | Redis: Key Value gratuito do Render perde dados ao reiniciar **[E]** |
| Worker | Binário **one-shot**: executa até esvaziar a fila ou gastar o tempo, e sai | Roda igual em cron, VPS ou serviço contínuo. Parar não perde trabalho | Daemon: exigiria host pago |
| Troca de catálogo | `ArcSwap<Catalog>`; em cada busca, um único `Arc` do início ao fim | Busca em andamento não vê dado mudando | Reiniciar o processo |
| Reconstrução | Verifica `catalog_version` no máximo a cada 30 min, sob demanda, sem laço em segundo plano | Não mantém o Neon acordado | Consultar a cada requisição |
| Portão de qualidade | Publica só se validar: carga pelo `loader`, cobertura mínima por categoria, recomendação de teste em orçamentos de referência, variação anômala em quarentena | Fonte com defeito não zera o site (F-04) | Publicação direta |
| Observabilidade | Log JSON; `collection_runs` como métrica; `/health` aditivo com versão, idade e cobertura; vigia externo | Barato e suficiente | Stack Prometheus: desproporcional |

### 4.3 Modelo de dados inicial

Dinheiro em `BIGINT` de centavos; tempo em `TIMESTAMPTZ`; `now()` do banco como relógio; estados em `TEXT + CHECK`, mais fáceis de migrar que `ENUM`.

| Tabela | Conteúdo essencial |
| --- | --- |
| `sources` | tipo, base legal/URL dos termos, `enabled`, limite de requisições, `monetizable` |
| `components` | identidade canônica; `specs JSONB`; `spec_provenance JSONB` (origem e data por campo); `spec_conflicts` |
| `listings` | `source_id` + `external_id` únicos; título bruto, GTIN/MPN; `component_id`; `mapping_status` (`pending`, `auto_exact`, `confirmed`, `rejected`) |
| `offers` | estado atual por listing: preço regular, à vista, moeda, vendedor, `seller_type`, `condition`, `availability` (três estados), `import_info`, URL, `affiliate_url`, `observed_at`, `last_checked_at` |
| `price_observations` | **só quando algo muda**: oferta, preço, disponibilidade, instante, `run_id`. Índice (`offer_id`, `observed_at`). Append-only |
| `jobs` | `kind`, `payload`, `status`, `attempts`, `run_after`, `locked_until`, `locked_by`, `last_error`, **`idempotency_key` único** |
| `collection_runs` | início, fim, status, lidos, alterados, rejeitados, erro; alimenta alertas |
| `review_queue` | decisões humanas: mapeamento ambíguo, spec nova, variação anômala |
| `catalog_snapshots` | versão monotônica, `gzip` do JSON, hash, relatório do portão, `published_at` |
| `notification_outbox` | alerta com chave de deduplicação; enviado depois do commit |
| `click_events` | agregado sem dado pessoal (fase comercial) |

**Regras de integridade:** uma observação mais antiga nunca sobrescreve a mais nova (`WHERE observed_at < EXCLUDED.observed_at`). Publicação de snapshot sob `pg_advisory_xact_lock`. `affiliate_url` fica fora do que o motor recebe, garantindo a neutralidade por construção e por teste.

**Volume estimado:** com 5.000 ofertas e a taxa medida de 10 em 24 alterações em 7 dias (cerca de 6% ao dia), são cerca de 300 linhas/dia, ou aproximadamente 40 MB/ano com índices. **Gravar toda observação 4 vezes ao dia daria 20.000 linhas/dia e estouraria 1 GB em cerca de um ano.** Por isso, a gravação é só por mudança.

### 4.4 Fila e concorrência

```sql
UPDATE jobs SET status='running', locked_by=$1, locked_until=now()+interval '10 min', attempts=attempts+1
WHERE id = (SELECT id FROM jobs
            WHERE status='queued' AND run_after <= now()
               OR status='running' AND locked_until < now()
            ORDER BY run_after FOR UPDATE SKIP LOCKED LIMIT 1)
RETURNING *;
```

- Sem transação aberta durante rede. A vaga é um lease renovado; se o worker morre, o job volta.
- Backoff exponencial com jitter; depois de N tentativas, `dead` + alerta.
- `idempotency_key` = fonte + tipo + janela: duas execuções não duplicam trabalho.
- Toda escrita é idempotente, porque um job pode rodar duas vezes depois de expirar o lease.

### 4.5 Viabilidade de hospedagem gratuita **[E]**

| Serviço | Limite real | Consequência |
| --- | --- | --- |
| **Render Free Web** | Dorme após 15 min sem tráfego; volta em cerca de 1 min; 750 h/mês por workspace; disco efêmero; pode reiniciar a qualquer hora | Serve a API. **Não executa worker** |
| **Render worker, cron, private service** | "Other service types don't support Free instances" | Pagos |
| **Render Postgres Free** | Expira em 30 dias; 14 dias de carência e depois é apagado; sem backup | **Inviável** para dado permanente |
| **Neon Free** | 100 CU-h/mês por projeto (cerca de 400 h a 0,25 CU); 1 GB; suspensão em 5 min, não desativável; 5 GB de egress; 6 h de restauração; ao esgotar, computação suspensa até o próximo ciclo | **Viável com disciplina** |
| **Supabase Free** | Pausa após 7 dias sem interação; 500 MB (fontes secundárias) | Pior encaixe para operação autônoma |
| **GitHub Actions** | Repositório privado (a API pública responde 404): US$ 12/mês, cerca de 2.000 min Linux 2-core. Job de até 6 h. Agendamento pode atrasar e até ser descartado sob carga | Viável como agendador, **com ressalva de termos** (abaixo) |
| **Oracle Always Free** | Sempre ligado, mas exige cartão; instância ociosa pode ser recolhida; cota teria caído em 2026 (fonte secundária, **[NC]**) | Plano B, com custo de operar um servidor |
| **Fly.io / Koyeb** | Sem computação gratuita contínua para contas novas (fontes secundárias) | Descartados |

**Orçamento estimado do Neon:** coleta 6 vezes/dia × 20 min (inclui os 5 min até suspender) = 60 h = 15 CU-h. Verificação de versão, no pior caso, a cada 30 min × 5 min acordado = 122 h = 30 CU-h. **Total em torno de 45 de 100 CU-h.** Consulta por requisição ou verificação a cada 5 min estouraria a cota (730 h × 0,25 = 182 CU-h). Egress: snapshot de 3 MB baixado a cada acordar, 48 vezes/dia, chegaria a 4,3 GB/mês. Por isso, comprimir e baixar só quando a versão mudar.

**Veredito:** é possível operar a **R$ 0 de hospedagem**, com **coleta periódica, não contínua**, e sem SLA. Feeds costumam mudar cerca de uma vez ao dia (fonte secundária), então 7 dias de validade toleram falhas de agendamento. Se o requisito for coleta contínua real ou confiabilidade garantida, há **custo inevitável**. Não consegui confirmar os preços atuais do Render: a página não trouxe os valores.

**Ressalva sobre GitHub Actions:** os termos proíbem "activity unrelated to the production, testing, deployment, or publication of the software project" e uso como parte de "serverless application" com carga desproporcional. Gerar o catálogo do próprio produto é defensável, mas é interpretação minha, não confirmação. O worker portátil reduz o custo de migrar.

### 4.6 Integrações reais verificadas **[E]**

| Fonte | O que foi confirmado | O que NÃO foi confirmado | Tratamento |
| --- | --- | --- | --- |
| **KaBuM! via Awin** | Programa existe; aceita pessoa física maior de 18; 2,30% 1P/2P; 1,15% marketplace; só compras na mesma sessão do último clique; atribuição de 1 dia; proíbe "search direto e indireto" | **Se há feed da KaBuM!**; se comparador é aceito; o que significa "search"; se o feed traz estoque | Primeira candidata. Depende de aprovação |
| **Awin (mecanismo geral)** | Feed por lista com data de atualização; chave própria; preço, link, imagem; retry e jitter recomendados | Campo de estoque na documentação lida; termos de uso dos dados | Adapter só depois de ver um feed real |
| **Amazon** | PA-API 5 descontinuada, substituída pela Creators API (documentação oficial) | Elegibilidade: fonte secundária cita 10 vendas em 30 dias; Brasil não confirmado | Sem automação. Sair da recomendação por vencimento é o caminho seguro. As políticas podem restringir exibir preço obtido fora da API **[D]** |
| **Mercado Livre** | Há relatos públicos de 403 em `/sites/MLB/search`, mesmo com token, desde o início de 2026; a documentação oficial retornou 403 para a ferramenta | Política oficial atual | **Não planejar antes de teste com credencial real** |
| **Shopee** | Só fontes de terceiros: GraphQL para afiliado aprovado | Documentação oficial não encontrada | Fora da primeira fase |
| **Terabyte, Pichau** | Terabyte aparece em redes de afiliados; nada oficial de feed. Pichau: nada encontrado | Tudo | Consultar as lojas |
| **Coleta na página da KaBuM!** | `robots.txt` não proíbe a página do produto, mas proíbe `/busca/*?` e `*?query=*`. Scrapers de terceiros existem e não são oficiais | Termos de uso | **Não automatizar sem autorização.** A rotina manual atual continua como ponte, seguindo `ATUALIZACAO_PRECOS.md` |
| **Telegram Bot** | Mensagens sem custo por padrão; até 1 msg/s por chat | | Canal recomendado para alertas de operação |

**Consequência:** hoje **não existe nenhuma fonte automática confirmada**. A arquitetura fica pronta sem ela, mas **a autonomia de preços depende de uma aprovação de terceiros**. Enquanto isso, o valor vem do adapter de importação do operador, que torna a rotina manual validada, com histórico e sem deploy.

## 5. Riscos e decisões pendentes

### Contradições entre requisitos

| Id | Contradição | Recomendação |
| --- | --- | --- |
| X-01 | **Autonomia × não inventar especificações.** Feed traz preço e título, não socket, TDP ou formato. Produto novo não pode ser recomendado sozinho | Preço e estoque automáticos; **especificação técnica de produto novo passa por revisão humana.** Sem isso, o item fica navegável, mas fora da recomendação |
| X-02 | **Worker contínuo × hospedagem gratuita** | Assumir coleta periódica, one-shot |
| X-03 | **Integração oficial × aprovação exige site funcionando** | Publicar a Fase Zero antes de pedir aprovação |
| X-04 | **Preços de até 7 dias × fontes manuais.** Sem feed, Lucas precisa coletar toda semana | Aceitar a rotina semanal como ponte |
| X-05 | **Monitor externo × dormir no Render.** Um monitor com intervalo menor que 15 min mantém a instância acordada; funcionários do Render já chamaram isso de abuso em fórum | Vigiar `collection_runs` no banco e checar o site com intervalo maior; **corrigir o runbook** |
| X-06 | **Determinismo × catálogo que muda.** Com troca de snapshot, a mesma consulta muda, e a página 2 pode vir de outra versão | Determinismo por par (`catalog_version`, instante). Expor a versão e reiniciar a paginação ao mudar |
| X-07 | **Correção × limite de recursos.** Exaustiva não cabe em 512 MB | Filtro prévio + enumeração ordenada, validada contra força bruta em catálogos pequenos |
| X-08 | **Roadmap × pedido:** histórico e alertas estão fora do escopo inicial (`ROADMAP.md:362-363`) | Separar: histórico como **dado** e alerta **operacional** agora; gráfico e alerta ao usuário continuam fora. **Confirmar** |
| X-09 | **Paridade com Python × evolução.** `make compare` trava o contrato em um backend que já falha no próprio teste, e que não terá banco | Congelar o Python e aposentar `compare` como portão quando o contrato mudar (F2). A reversão passa a ser a imagem anterior |
| X-10 | **Comissão no marketplace × loja própria.** Metade da comissão em marketplace, e 19 de 26 ofertas são marketplace; a mais barata tende a ser a que menos paga | Manter a neutralidade. Tratar como risco de receita, não de ranking |

### Riscos técnicos

| Tipo | Risco | Mitigação |
| --- | --- | --- |
| Integridade | Mapeamento errado liga preço ao produto errado. **Já aconteceu** (B8) | Auto só por GTIN/MPN exato; título similar vai para revisão; nunca por similaridade sozinha |
| Integridade | Promoção ou erro no feed gera preço absurdo | Variação acima de limiar vai para quarentena; manter o anterior e marcar `stale` |
| Integridade | Feed vazio ou parcial marca tudo como esgotado | Portão: queda brusca de itens aborta a execução; ausência no feed vira `unknown`, nunca `false` |
| Integridade | Backup: Neon Free só restaura 6 h | `pg_dump` diário cifrado como artefato privado; ensaio de restauração |
| Concorrência | Dois workers (reexecução manual) | Lease + idempotência + advisory lock |
| Concorrência | Observação antiga chega depois | Comparação por `observed_at` no `UPDATE` |
| Concorrência | Troca de catálogo durante busca | `Arc` fixo por busca |
| Performance | A-07: catálogo grande estoura CPU e memória | Resolver antes de ampliar o catálogo; limite de trabalho real e teste de carga com 5.000 itens |
| Performance | Filtro no navegador (A-15) | Endpoint paginado aditivo |
| Performance | Cold start: até cerca de 1 min + Neon | Subir com `catalog.json` embutido e atualizar depois. **Atenção:** o arquivo pode estar velho; a regra de validade continua valendo |
| Performance | Migração em Neon suspenso, conexão caída | Retry com backoff; timeouts; `max_connections` baixo |
| Autonomia | Agendamento desativa ou falha em silêncio | Vigia externo sobre "última execução bem-sucedida". **Sem isso, a autonomia é ilusória** |
| Segurança | Segredos do banco e das fontes em CI | Secrets, usuários separados: API só leitura; worker com escrita |
| Legal | Uso de preço, imagem e dados de loja | Só com base registrada em `sources`; revisão jurídica nas fases comerciais |
| Custo | Compilar Rust em cada execução esgota os minutos | Binário compilado uma vez e reutilizado |

### Custos operacionais inevitáveis

Domínio; tempo de operador; eventual contador e revisão jurídica. Saindo da faixa gratuita: banco, host ou cron. **Benchmark rastreável** para ranking por objetivo pode ter custo de licença; não há fonte definida.

### Pontos que exigem intervenção humana mesmo na arquitetura final

1. Cadastrar e aprovar contas em Awin e outros programas; renovar credenciais.
2. Confirmar specs de produto novo e mapeamentos ambíguos.
3. Decidir quarentenas e responder a alertas.
4. Aprovar mudanças de contrato e publicações.
5. Revisar termos das fontes e documentos legais.
6. Validar a origem de benchmarks.

### Decisões que preciso de você

| # | Decisão | Minha recomendação | O que trava |
| --- | --- | --- | --- |
| D1 | **Enviar a especificação funcional** | Anexar ao repositório como base do `PRODUCT_SPEC.md` | Fecha a seção 3 |
| D2 | Publicar a Fase Zero | Sim, depois de F0 | Tudo; aprovação das fontes |
| D3 | Onde roda o worker | GitHub Actions one-shot, ciente da ressalva dos termos | F4 |
| D4 | Banco | Neon Free | F2 |
| D5 | Orçamento mensal | Definir teto, mesmo que zero | D3, D4 |
| D6 | Candidatar-se à Awin/KaBuM!; PF ou PJ | Candidatar-se como PF, se contador concordar | F6 |
| D7 | Amazon na recomendação | Deixar vencer; sem automação até haver elegibilidade | F0 |
| D8 | Marketplace, usado, importado | Aceitar marketplace e importado com indicação clara; usado só com campo de condição | F8 |
| D9 | Plataformas prioritárias | AM4/AM5 e LGA1700, além de Xeon já existente | F8 |
| D10 | Canal de alerta | Telegram | F7 |
| D11 | Aposentar `make compare` e congelar o Python | Sim, ao iniciar F2 | F1 |
| D12 | Histórico e alertas no escopo (X-08) | Como descrito em X-08 | F2, F7 |

## 6. Plano de implementação

Regras de todas as fases: testes antes do código; nada de dado fictício no catálogo (fixtures só em testes, claramente marcadas); mudanças de contrato só aditivas, salvo decisão explícita; `DATABASE_URL` ausente mantém o comportamento por arquivo até F3 ser aprovada em produção.

### F0 — Fechar a Fase Zero

- **Objetivo:** publicar a correção já pronta e estancar produção com peças esgotadas.
- **Arquivos:** `catalog/mod.rs`, `BuildPanel.tsx`, `ConfigSlots.tsx`, `flows.spec.ts`, `visual-a11y.spec.ts`, runbook, contrato, `data/catalog.json`.
- **Dependências:** D2, D7; Docker ligado.
- **Concluído quando:** todos os bloqueadores F-01 a F-03 de `phase-zero-readiness.md` resolvidos; imagem construída e 429 validado; produção mostra `/health` novo.
- **Testes:** oferta de 8 dias fora; estoque na bancada; E2E com orçamento que garanta comparação e paginação; `docker compose up --wait`.
- **Riscos:** poucas recomendações depois dos 7 dias (1 a R$ 3.000 sem Amazon); fragilidade F-04 segue até F9.

### F1 — Base de engenharia

- **Objetivo:** CI, workspace e documentação honesta antes de mudanças grandes.
- **Arquivos:** `.github/workflows/ci.yml` (novo), `backend/Cargo.toml` → workspace, `Dockerfile*` (caminhos), `AGENTS.md`, `API_CONTRACT.md`, `DEPLOY_RENDER.md`, novos `ARCHITECTURE.md` e `IMPLEMENTATION_PLAN.md`.
- **Dependências:** F0; D11.
- **Concluído quando:** CI roda fmt, clippy, cargo test, vitest, lint, build e E2E; o build do Docker continua igual; API sem mudança observável.
- **Testes:** suíte atual sem alteração; `cargo audit` no CI; correção de `test_real_catalog.py` ou congelamento do Python.
- **Riscos:** mudança de caminho quebrar `Dockerfile.render`, que copia diretórios um a um.

### F2 — PostgreSQL e importador

- **Objetivo:** esquema, migrações e importação do catálogo atual, sem nenhum uso em produção.
- **Arquivos:** `crates/db/` (novo), `migrations/`, `.sqlx/`, comando `import-catalog` e `export-catalog`, `compose.yaml` (Postgres **só** para desenvolvimento), CI com serviço Postgres.
- **Dependências:** F1; D4, D12.
- **Concluído quando:** ida e volta `catalog.json → banco → catalog.json` preserva semântica; importar duas vezes não muda nada; restauração de backup ensaiada.
- **Testes:** propriedade de ida e volta contra o catálogo real; restrições (preço > 0, referências, moeda); migração em banco vazio e em banco já populado; `cargo sqlx prepare --check`.
- **Riscos:** o campo `note` em texto livre tem vendedor e valor à vista: extrair por script sem inventar; o que não for inequívoco fica nulo.

### F3 — Snapshot e troca a quente

- **Objetivo:** API serve o catálogo vindo do banco, sem deploy, com queda segura para o arquivo.
- **Arquivos:** `api/app.rs` (`AppState`), `main.rs`, `config.rs`, `catalog/loader.rs`, `dto.rs` (versão), `openapi.json`, `API_CONTRACT.md`, `guards.ts`.
- **Dependências:** F2.
- **Concluído quando:** publicar snapshot muda a resposta sem reiniciar; banco fora do ar mantém o último válido; snapshot inválido é recusado; resposta traz `catalog_version`; `/health` não toca o banco.
- **Testes:** troca durante 100 buscas concorrentes sem resposta mista; banco indisponível na subida e durante a execução; memória durante a troca; contagem de conexões para confirmar a suspensão do Neon.
- **Riscos:** dois catálogos em memória na troca, em instância de 512 MB; a versão nova na resposta precisa ser aceita pelos `guards.ts`.

### F4 — Fila e worker

- **Objetivo:** worker one-shot confiável, ainda sem fonte real.
- **Arquivos:** `crates/worker/` (novo), `db/jobs.rs`, `collection_runs`, workflow agendado (**sem ativar** até D3).
- **Dependências:** F3; D3, D5.
- **Concluído quando:** matar o processo em qualquer ponto não perde nem duplica; job esgotado vira `dead`; dois workers não pegam o mesmo job.
- **Testes:** injeção de falhas; concorrência real em Postgres; lease expirado; idempotência; adapter falso **só em teste**.
- **Riscos:** lease menor que a duração do job; termos do GitHub Actions.

### F5 — Importação do operador, histórico e portão de qualidade

- **Objetivo:** tornar a rotina manual uma fonte validada: primeira entrega real de valor, sem depender de terceiros.
- **Arquivos:** adapter `operator_import`, `price_observations`, `publish.rs` (portão), `review_queue`, `ATUALIZACAO_PRECOS.md`, `check_prices.rs`.
- **Dependências:** F4.
- **Concluído quando:** Lucas atualiza preços com um CSV, sem editar JSON nem publicar imagem; histórico só grava mudanças; preço anômalo vai para quarentena; portão barra catálogo que zeraria recomendações.
- **Testes:** ofertas com ordem invertida; arquivo vazio/parcial; os cenários de F-04 pelo portão; reprodução dos dados reais de 25/10 → 01/11.
- **Riscos:** o portão travar uma publicação correta quando várias peças esgotam de fato: precisa de alerta claro.

### F6 — Primeira integração oficial

- **Objetivo:** feed autorizado no ar.
- **Arquivos:** `adapters/awin.rs` (se aprovado), mapeamento GTIN/MPN, `sources`.
- **Dependências:** F5; **D6; aprovação do programa; ver um feed real.** Sem aprovação, a fase fica bloqueada, sem afetar as demais.
- **Concluído quando:** preços da fonte atualizam sem humano por 14 dias seguidos; 100% dos mapeamentos automáticos conferem em amostra; termos arquivados.
- **Testes:** fixture de **formato real, com dados anonimizados e fora do catálogo**; download interrompido; `ETag`/data de atualização; jitter.
- **Riscos:** feed inexistente ou sem estoque; se não trouxer estoque, a oferta fica `unknown` e **não** será recomendável: isso pode inviabilizar a fonte. Avaliar antes de codar.

### F7 — Observabilidade, notificações e recuperação

- **Objetivo:** o sistema avisa quando para, inclusive quando o worker nem roda.
- **Arquivos:** `notification_outbox`, sender, `/health` aditivo (recomendações possíveis nos orçamentos de referência, idade do snapshot), workflow de vigia, backup diário.
- **Dependências:** F4; D10. Pode correr em paralelo a F6.
- **Concluído quando:** cada falha simulada gera 1 alerta sem duplicar: coleta parada, fonte fora, zero recomendações, cota do banco próxima, backup falho; restauração ensaiada.
- **Testes:** deduplicação; falha do canal não bloqueia a coleta; simulação de agendamento parado; recuperação de execução interrompida.
- **Riscos:** o vigia também depender da mesma infraestrutura: precisa ser independente.

### F8 — Catálogo normalizado e regras completas

- **Objetivo:** dados confiáveis para várias plataformas.
- **Arquivos:** `spec_provenance`, `domain/component.rs`, `compatibility/rules.rs`, `power.rs`, `catalog/loader.rs`, `labels.ts`, limpeza de B8.
- **Dependências:** F5; D8, D9.
- **Concluído quando:** zero links falsos; regra para armazenamento, memória da CPU, conector da fonte e dimensões, com `unknown` quando faltar dado; chipset/BIOS deixa de ser `confirmed` só por socket; cobertura do `ROADMAP.md` 3.4 atingida com dados reais.
- **Testes:** tabela de casos por plataforma; regressão de A-11 e A-12; auditoria de proveniência; **nenhum campo sem fonte**.
- **Riscos:** regras novas derrubarem o número de recomendações, porque mais casos viram `unknown`. É o resultado correto, mas precisa de dados suficientes. Trabalho humano intenso.

### F9 — Motor: busca correta

- **Objetivo:** eliminar A-01, A-02, A-03, A-04, A-05 e A-07.
- **Arquivos:** `mounting/generator.rs`, `catalog/mod.rs`, `recommend.rs`, `dto.rs`, novo `mounting/offers.rs`, `benches/engine.rs`, `tests/`.
- **Abordagem:** (1) escolher a melhor oferta **válida** por componente; (2) separar peças elegíveis antes do produto cartesiano; (3) agrupar por classes compatíveis (socket, memória, formato); (4) enumerar os k menores totais por fila de prioridade, sem listar tudo; (5) GPU por objetivo, não pela presença de iGPU; (6) limite real de trabalho, com `search_truncated` e métricas na resposta 200; (7) `review_candidates` agregado por motivo, em vez de listar 50.000 combinações. **Este item muda contrato**; requer justificativa e sua aprovação.
- **Dependências:** F8 para os dados; A-01 e A-02 podem ser adiantados se F-04 for urgente.
- **Concluído quando:** toda GPU e CPU elegível é considerada; resultado igual à força bruta; 5.000 componentes sem estourar memória; site não zera com 1 oferta esgotada, se houver alternativa.
- **Testes:** **propriedade: poda × exaustiva em milhares de catálogos pequenos gerados**; ordem do arquivo não altera o resultado (embaralhar); neutralidade com e sem `affiliate_url`; carga em 1 núcleo; a mesma suíte de mutações usada na Fase Zero.
- **Riscos:** contar exatamente sem enumerar é difícil: `total` pode precisar virar limite inferior. Decidir isso no contrato, sem aproximar em silêncio.

### F10 — Motor: ranking, diversidade e orçamento mínimo

- **Objetivo:** Q-25 a Q-28, além de quantidade de RAM e disco (A-13).
- **Arquivos:** `ranking.rs`, `generator.rs`, novo endpoint de orçamento mínimo, `validation.rs`, `dto.rs`, tabela de benchmark com fonte.
- **Dependências:** F9. **Ranking por desempenho exige uma fonte de benchmark rastreável, que hoje não existe.** Sem ela, entregar só critérios mensuráveis: preço, núcleos, memória, armazenamento.
- **Concluído quando:** orçamento mínimo devolvido pelo backend produz recomendação real; orçamento maior revela opção objetivamente superior, se houver; lista sem dezenas de quase iguais; critérios públicos.
- **Testes:** propriedade de Pareto (nenhum resultado dominado); determinismo; orçamento mínimo = menor total elegível da força bruta.
- **Riscos:** pontuação parecer ciência sem dado. Regra: nenhum critério sem origem pública.

### F11 — Experiência do usuário

- **Objetivo:** mostrar o que o motor passou a oferecer. **Não é frontend novo:** é evolução do atual.
- **Arquivos:** `features/recommend/*`, `features/build/*`, `pages/Budget.tsx`, `catalogStore.ts`, `api/guards.ts`, endpoint paginado.
- **Dependências:** F9, F10.
- **Concluído quando:** lista de compra visível, com vendedor, data e aviso de frete; itens do `ROADMAP.md` seção 5 resolvidos; uma pessoa sem conhecimento técnico conclui a jornada.
- **Testes:** Vitest, Playwright em 320 px, 390 px e desktop; teclado; a11y; E2E dos dois fluxos hoje ignorados.
- **Riscos:** seguir `docs/design/` e o workflow frontend; não duplicar regra de negócio.

### F12 — Infraestrutura comercial

- **Objetivo:** afiliados, eventos e páginas institucionais.
- **Arquivos:** `dto.rs` (`affiliate_url`), redirecionador, `click_events`, novas rotas de frontend.
- **Dependências:** F6, F11; aprovação; revisão jurídica.
- **Concluído quando:** critérios da seção 10 do roadmap; ranking idêntico com e sem afiliado, comprovado por teste.
- **Testes:** neutralidade; atribuição real em compra de teste, se o programa permitir; sem dado pessoal desnecessário.
- **Riscos:** regra de mesma sessão e 1 dia reduz a comissão de compras em vários dias; `noreferrer` e `rel="sponsored"` atuais podem afetar a atribuição (F-17).

### Ordem e dependências

```text
F0 → F1 → F2 → F3 → F4 → F5 ─┬→ F6 (bloqueada por aprovação externa) ─┐
                             ├→ F7                                    │
                             └→ F8 → F9 → F10 → F11 ──────────────────┴→ F12
```

**Primeiro valor visível:** F5, quando atualizar preços deixa de exigir deploy. **Primeira autonomia real:** F6, que depende de terceiros. **Primeira melhora de recomendação:** F9. Se a fragilidade de F-04 não puder esperar, A-01 e A-02 podem ser adiantados como correção isolada, antes de F2. **Essa é a principal concessão que eu consideraria à ordem pedida.**

## 7. Documentação proposta

Nenhum destes foi criado. Não existem hoje `PRODUCT_SPEC.md`, `ARCHITECTURE.md` nem `IMPLEMENTATION_PLAN.md`.

| Arquivo | Ação | Conteúdo |
| --- | --- | --- |
| `docs/PRODUCT_SPEC.md` | **Criar, após D1** | Especificação recebida, com identificadores de requisito e critérios de aceitação. Sem ela, eu estaria inventando |
| `docs/ARCHITECTURE.md` | Criar em F1 | Seção 4, mais decisões e alternativas rejeitadas |
| `docs/IMPLEMENTATION_PLAN.md` | Criar em F1 | Seção 6, com status por fase e evidência de conclusão |
| `docs/ROADMAP.md` | Manter; pequena atualização | Continua como direção comercial; apontar para os novos documentos; ajustar escopo por X-08 |
| `docs/API_CONTRACT.md` | Corrigir em F1; atualizar a cada mudança | Números defasados; campos novos |
| `docs/DEPLOY_RENDER.md` | Reescrever em F1 | Descreve topologia que não é a real |
| `docs/process/ATUALIZACAO_PRECOS.md` | Atualizar em F0 e F5 | Responsável, 7 dias, monitor (X-05), importação |
| `AGENTS.md` | Atualizar em F1 | Remover o veto ao backend; incluir banco e worker |
| `docs/BACKLOG.md` | Atualizar | Referenciar fases; fechar itens conforme forem concluídos |
| `MIGRATION_PLAN.md`, `MIGRATION_STATUS.md`, `FRONTEND_REBUILD_STATUS.md` | Avaliar arquivamento em `docs/archive/` | São históricos; só mover com sua aprovação |

## 8. Fontes externas

- Render: [Deploy for Free](https://render.com/docs/free), [Community: rate limit e keep-alive](https://community.render.com/t/does-my-application-web-service-get-rate-limited/22445)
- Neon: [Plans](https://neon.com/docs/introduction/plans)
- PostgreSQL: [SELECT, locking clause](https://www.postgresql.org/docs/current/sql-select.html)
- SQLx: [query! e modo offline](https://docs.rs/sqlx/latest/sqlx/macro.query.html), [migrate!](https://docs.rs/sqlx/latest/sqlx/macro.migrate.html)
- GitHub: [Actions limits](https://docs.github.com/en/actions/reference/limits), [eventos de workflow](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows), [cobrança](https://docs.github.com/en/billing/concepts/product-billing/github-actions), [termos](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features)
- Awin/KaBuM!: [guia de feed](https://help.awin.com/developers/docs/product-feed-publisher-guide-intro), [perfil KaBuM!](https://ui.awin.com/merchant-profile/17729), [programa KaBuM!](https://kabum.com.br/hotsite/afiliados/), [robots.txt](https://www.kabum.com.br/robots.txt)
- Amazon: [deprecação da PA-API 5](https://affiliate-program.amazon.com/creatorsapi/docs/en-us/paapiv5-deprecation); secundária: [Keywordrush](https://www.keywordrush.com/blog/amazon-creator-api-what-changed-and-how-to-switch/)
- Mercado Livre: [Erro 403](https://developers.mercadolivre.com.br/erro-403); relatos não oficiais: [Reclame Aqui](https://www.reclameaqui.com.br/mercado-livre/erro-403-no-endpoint-sites-mlb-search-da-api-do-mercado-livre-impactando-a_9Ltak28lvD2yZJeY/), [issue no GitHub](https://github.com/RafaPato/Loja-Pato-Stuido-3d/issues/5)
- Shopee: [SDK de terceiros](https://github.com/gregojoao/shopee-affiliate)
- Telegram: [Bots FAQ](https://core.telegram.org/bots/faq)
- Hospedagem (secundárias): [comparação de setembro de 2026](https://flaviocopes.com/hosting-free-tiers/), [opções sempre ligadas](https://livemy.app/blog/free-hosting-that-doesnt-sleep)
