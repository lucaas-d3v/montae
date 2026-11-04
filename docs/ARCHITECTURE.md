# Montaê — Arquitetura

**Versão:** 1.3 · **Data:** 04/11/2026 · **Situação:** direção aprovada em 02/11/2026. M1 e M2 implementadas; M3 (com a base de M5 e M6) e M4 implementadas no branch `feat/m1-m2`, **sem publicação e sem coleta real**: nenhuma fonte oficial está autorizada. O que está implementado aparece marcado como tal; o restante continua só no papel.
**Requisitos:** `docs/PRODUCT_SPEC.md` (RF, DA, PT, CA, C, P). **Fases:** `docs/IMPLEMENTATION_PLAN.md`. **Estado atual medido:** `docs/audit/auditoria-e-plano-arquitetura.md`.

**Marcações:** **[E]** fonte externa consultada · **[S]** fonte secundária · **[NC]** não confirmado · **[prov.]** depende de decisão pendente do proprietário.

## 1. Mudanças em relação à auditoria

A especificação invalidou partes do que propus antes:

| Proposta da auditoria | Agora | Motivo |
| --- | --- | --- |
| Snapshot inteiro publicado ao fim da coleta | **Publicação por oferta/produto**, com leitura incremental | RF-89, PT-03 |
| Portão bloqueia publicação que reduza recomendações | Portão valida **a fonte e a oferta**. Queda de recomendações só alerta | RF-89: alteração válida não pode esperar |
| Importação manual pelo operador (F5) | **Removida**, salvo exceção temporária em C-02 | RF-32, RF-42 |
| Coleta 6 vezes ao dia | **A cada hora** | RF-01 |
| GitHub Actions como agendador | **Rebaixado:** não comporta os limites | Seção 7 |
| Neon já escolhido | **Comparação na implementação** | RF-73 |
| Validade de 7 dias | **6 horas** | RF-02 |
| Alertas só operacionais; histórico sem gráfico | Notificações ao usuário e gráfico público entram | RF-11 a 15, RF-23 a 26 |

## 2. Princípios

1. **O motor não acessa o banco.** A API mantém um modelo de leitura imutável em memória. O motor continua função pura de catálogo, pedido e relógio (já é, em `search_at`).
2. **Desconhecido continua desconhecido** (DA, PT-05): preço, estoque, frete e especificações nunca recebem valor presumido.
3. **O banco é a única memória do worker** (PT-02). Nenhum estado em disco ou variável sobrevive como verdade.
4. **Cada escrita é idempotente,** porque qualquer tentativa pode ser repetida.
5. **Falha da coleta não derruba o site.** Ela expira dados com segurança e alerta.
6. **Nenhuma loja é integrada** sem API ou feed oficial e termos verificados (RF-32, PT-09).

## 3. Visão geral

```text
 Fontes oficiais verificadas            Agendador externo (a cada hora)
 (nenhuma confirmada até hoje)                   │ apenas acorda o worker
        │                                        ▼
        │              ┌──────── montae-worker (processo separado, RF-74) ───────┐
        └─────────────►│ 1 Reivindica a loja vencida (uma por vez, RF-75)        │
                       │ 2 Adapter lê a fonte                                    │
                       │ 3 Pré-validação do lote                                 │
                       │ 4 Por oferta: normaliza → valida → commit + evento      │
                       │ 5 Atualiza loja, confiabilidade e execução              │
                       └───────────────────────┬─────────────────────────────────┘
                                               ▼
 ┌───────────────────────────── PostgreSQL ──────────────────────────────────────┐
 │ stores · store_attempts · components · listings · offers · offer_events        │
 │ price_points · catalog_changes · review_items · admin_* · audit_log            │
 │ users · watches · notification_prefs · notifications · outbox                  │
 └───────┬───────────────────────────────────────────────┬───────────────────────┘
         │ leitura incremental (catalog_changes)         │ entrega fora da transação
         ▼                                               ▼
 montae-api (HTTP, Render)                      Sender: central, Web Push, e-mail
  ArcSwap<ModeloDeLeitura> → motor puro                  alertas críticos ao responsável
         ▲                                               ▲
 React + nginx (mesma imagem)                  Vigia externo: worker parado, fila atrasada
```

**Código:** Cargo workspace com `core` (domínio, compatibilidade, motor), `db`, `api`, `worker`. A API não carrega adapters; o worker não carrega axum. **Implementado em M1 e M2:** `backend/crates/core` (`montae-core`), `backend/crates/db` (`montae-db`) e a API no pacote raiz do workspace; o worker entra em M4. **Implementado em M3:** a API lê o catálogo do banco quando há `DATABASE_URL` (`backend/src/source.rs`); as regras de oferta, loja e histórico são funções puras em `montae_core::lifecycle`, e `montae-db` só lê fatos, chama essas funções e grava o resultado.

## 4. Modelo de dados

Dinheiro em `BIGINT` de centavos; tempo em `TIMESTAMPTZ`, com `now()` do banco como relógio. Estados em `TEXT + CHECK`.

| Tabela | Conteúdo essencial | Requisitos |
| --- | --- | --- |
| `stores` | tipo de fonte, URL dos termos, data de verificação dos termos, `status`, falhas consecutivas, `next_attempt_at`, confiabilidade calculada e ajustada, campos fornecidos pela fonte | RF-09, 32, 34 a 38, 80, PT-02 |
| `store_attempts` | início, fim, duração, resultado, ofertas lidas e atualizadas, tipo de erro | RF-79 |
| `components` | identidade canônica; `specs JSONB`; proveniência por campo; `status` (ativo, descontinuado) | RF-22, 33, PT-05 |
| `listings` | anúncio por loja + `external_id`, título bruto, GTIN/MPN, `component_id` opcional, situação e pontuação da correspondência, `duplicate_of` | RF-84 a 88 |
| `offers` | estado atual por anúncio: preço (nulo se desconhecido), moeda, vendedor, `availability` (confirmada, indisponível, desconhecida), URL, `verified_at`, `source_updated_at`, `state`, contador de falhas, `suspect_count` | RF-02, 03, 16 a 19, 41 |
| `offer_events` | **append-only:** mudança de preço, indisponível, voltou, suspeita, suspensa, reativada, com execução e instante | RF-29, 30, PT-07 |
| `price_points` | por oferta e dia civil: primeiro e último preço do dia | RF-27, 28 |
| `catalog_changes` | sequência monotônica por oferta ou produto alterado; a API lê daqui | RF-89, PT-03 |
| `review_items` | ofertas para revisão, decisão e autor | RF-41, 42 |
| `admins`, `admin_sessions`, `recovery_codes`, `security_contacts`, `login_attempts` | autenticação e recuperação | RF-46 a 70 |
| `audit_log`, `audit_archive` | ação e data; 90 dias + 90 dias arquivados | RF-43 a 45 |
| `users`, `watches`, `notification_prefs`, `notifications`, `push_subscriptions` | acompanhamento; **dependem de C-08** | RF-10 a 15, 31 |
| `outbox` | envio depois do commit, com chave de deduplicação | RF-10, 57, PT-10 |

**Implementado em M2** (`backend/crates/db/migrations`): `catalog_info`, `components` (com `status` e posição no catálogo), `component_specs`, `component_spec_conflicts`, `stores` (com as colunas de fila), `store_attempts`, `offers` (com `origin`), `offer_events` e `price_points`. Diferença em relação à tabela acima: as especificações ficam em linhas (`component_specs`), não em `specs JSONB`. A ordem das specs aparece nas respostas da API, e JSONB não a preserva; uma linha por campo também comporta a proveniência por campo. `listings`, `catalog_changes`, `review_items`, `admin_*`, `audit_log`, `users` e `outbox` ficam para as fases que os usam.

**Implementado em M3** (`migrations/20261102200000_ciclo_de_vida_e_historico.sql`, só acréscimos):

- `offers`: `last_checked_at` (última observação aplicada, para idempotência), `removed_at` (saída do catálogo, sem apagar), preço suspeito à espera de confirmação (`suspect_*`). `observed_at` continua sendo a última verificação **aceita**.
- `stores`: `suspended_at` e `revalidation_cutoff` (RF-37 a RF-40).
- `offer_events`: tipos `availability_unknown`, `removed` e `restored`; evento único por oferta, instante e tipo.
- `catalog_info.revision`: número que toda escrita nas tabelas publicadas incrementa, por gatilho, na mesma transação. **Substitui `catalog_changes`** nesta fase: a API compara a revisão e recarrega o catálogo publicado inteiro quando ela muda. Com 163 componentes, cada carga transfere cerca de 144 KB; com o worker de hora em hora, até 24 cargas por dia. Com 5.000 componentes, isso chegaria a 4,3 GB/mês de egress, perto da cota de 5 GB: **antes de o catálogo crescer, a leitura passa a ser incremental**, por oferta alterada.
- Proteções no banco, valendo para qualquer código: moeda da oferta fixa, histórico só acrescentado (sem `UPDATE`, `DELETE` ou `TRUNCATE`; no ponto do dia, só o último preço avança). Lista completa em `docs/db/OPERACAO_BANCO.md`.

**Volume do histórico:** com 5.000 ofertas e 6% de alteração diária (medido entre 25/10 e 01/11), são cerca de 300 mudanças/dia e, no máximo, 2 pontos por oferta/dia: cerca de **40 MB/ano** com índices. **Retenção indefinida (RF-21) cabe por anos em 500 MB ou 1 GB,** mas o conjunto das outras tabelas precisa de acompanhamento e alerta aos 70% da cota.

## 5. Máquinas de estado

### Loja

```text
ACTIVE ──falha 1──► DEGRADED ──falha 2──► DEGRADED ──falha 3──► SUSPENDED
  ▲                    │ sucesso                                   │ coleta OK
  └────────────────────┘◄──── todas validadas ── RECOVERING ◄──────┘
                                                 (revalida oferta a oferta; RF-39, 40, 83)
```

### Oferta (situação, independente do estoque)

**Implementado em M3** (`montae_core::lifecycle::offer`), com uma diferença em relação à tabela abaixo: só a saída do catálogo e a suspeita de preço são gravadas na oferta. As demais situações são **derivadas**, sempre pela mesma função (`effective_status`), a partir da oferta, da loja e do relógio:

| Situação efetiva | Como surge | Publicada? |
| --- | --- | --- |
| `active` | Nenhuma regra abaixo se aplica. Validade (`stale`) e estoque seguem com o motor, pelo relógio | Sim |
| `suspended` · `store_suspended` | Loja em `SUSPENDED` | Não |
| `suspended` · `suspect_price` | Preço suspeito sem confirmação | Não |
| `pending_validation` · `store_recovering` | Loja em `RECOVERING` e oferta verificada antes da suspensão | Não |
| `removed` · `withdrawn` | Oferta fora do catálogo | Não; só o histórico |

`retained` e `stale` não são gravados: a idade da última verificação aceita decide, a cada busca, e uma oferta vence sozinha mesmo sem worker. `review` (RF-41) fica para M10, com C-06. A loja segue `ACTIVE → DEGRADED → SUSPENDED → RECOVERING` (`montae_core::lifecycle::store`), e o banco grava cada tentativa (`montae_db::lifecycle`), pronto para o worker de M4.

Tabela original, mantida como referência:

| Estado | Entra em recomendação? | Visível? | Saída |
| --- | --- | --- | --- |
| `valid` | Sim | Sim | Falha, suspeita, 6 h |
| `retained` (última verificação falhou, menos de 6 h) | Sim | Sim, com data | Sucesso → `valid`; 6 h → `stale` |
| `stale` | **Não** (RF-02) | Sim, "desatualizado" | Coleta confirma |
| `suspect` | **Não** (RF-17) | Sim, com aviso | Nova verificação; depois de 1 h (RF-18); saída em aberto: **C-05** |
| `store_suspended` | **Não** | Sim, com aviso e último preço como desatualizado (RF-81, 82) | Revalidação individual (RF-39) |
| `review` | **Não** | Sim, com aviso | Decisão do administrador (RF-42) |
| `removed` | Não | Só histórico (RF-22) | Reativação administrativa |

### Precedência entre regras (PT-04, P-01)

A primeira linha aplicável vence:

| # | Condição | Efeito |
| --- | --- | --- |
| 1 | Administrador removeu ou manteve suspensa | Respeita a decisão; coleta não reativa sozinha |
| 2 | Loja em `SUSPENDED` (3 falhas) | **Suspensão imediata, mesmo com menos de 6 h** (RF-81) |
| 3 | Preço suspeito | Suspensão da oferta (RF-17) |
| 4 | Idade desde a última verificação bem-sucedida acima de 6 h | `stale`, **calculado também pela API**, sem depender do worker. Se o worker morrer, as ofertas expiram sozinhas |
| 5 | Falha com menos de 6 h | `retained` |

**Consequência:** como 3 falhas chegam em até cerca de 4 h (0, 2 e 4 h com a loja sozinha), a retenção de 6 h quase não se aplica no nível da loja. Ela protege contra **atraso de fila e queda do worker**.

## 6. Capacidade da coleta horária (PT-01, C-01)

**Regra física:** uma loja por vez significa que `rodada = Σ duração saudável + Σ tentativas travadas`. Cumprir 1 h exige `rodada ≤ 60 min`.

**Sem falhas, por duração média de cada loja:**

| Duração por loja | Máximo de lojas em 1 h |
| --- | --- |
| 1 min | 60 |
| 5 min | 12 |
| 10 min | 6 |
| 30 min | 2 |

**Com lojas travadas no limite de RF-76 (exemplo: 5 lojas de 5 min cada):**

| Lojas travadas | Rodada | Atraso das saudáveis, em relação a 1 h | Relação com 6 h |
| --- | --- | --- | --- |
| 0 | 25 min | Nenhum | Folga |
| 1 | 80 min | 20 min | Folga |
| 2 | 135 min | 75 min | Folga |
| 3 | 190 min | 130 min | Folga |
| 5 (todas) | 300 min | 240 min | No limite: tudo perto de `stale` |
| 1 com insistência de 2 h (RF-77), aplicada sem critério | 140 min | 80 min | Folga |

**Conclusão:** o catálogo sustenta atrasos, mas **a coleta "a cada hora" não é garantida** com uma única fila. Só o proprietário decide o que isso significa: a arquitetura mantém a regra de uma loja por vez e mede o atraso, sem reduzir a frequência em silêncio.

**Como a fila prioriza, sem mudar as regras de produto [prov.]:**

1. Vencida primeiro, ordenada por verificação mais antiga. Saudáveis antes de problemáticas.
2. **Timeout de inatividade curto** (por exemplo, 60 s sem bytes). Uma fonte fora do ar falha em segundos, sem gastar a hora. RF-76 fica como teto absoluto.
3. RF-77 é uma permissão ("pode insistir"): só se aplica se nenhuma loja saudável estiver vencida. Com outras lojas no ar, ela raramente ocorrerá.
4. `queue_lag` é uma métrica de primeira classe: atraso acima de 90 min alerta o responsável.
5. Se as lojas saudáveis passarem de 60 min de forma estável, o sistema **alerta**, sem pular lojas.

## 7. Worker, fila e hospedagem

### Fila persistente (PT-02)

A fila **é a tabela `stores`**: a próxima loja é uma consulta sobre `next_attempt_at`, com `FOR UPDATE SKIP LOCKED` **[E]** e lease.

```sql
UPDATE stores SET attempt_token=$1, lease_until=now()+interval '10 min'
WHERE id=(SELECT id FROM stores
          WHERE next_attempt_at<=now() AND (lease_until IS NULL OR lease_until<now())
          ORDER BY health_rank, verified_at NULLS FIRST
          FOR UPDATE SKIP LOCKED LIMIT 1)
RETURNING *;
```

- **Reinicialização:** ao subir, o worker lê o estado. Tentativa cujo lease venceu é registrada como `interrupted` e não conta como falha da loja (a causa foi o worker). **CA-08.**
- **Sequencial de verdade (RF-75):** `pg_try_advisory_lock` global; um segundo processo sai sem fazer nada.
- **Sem transação longa:** a rede fica fora de transações; cada oferta é um commit curto.
- **Observação antiga:** `UPDATE ... WHERE verified_at < EXCLUDED.verified_at`.
- **Cadências (padrão [prov.], C-14 e C-15):** erro de loja segue RF-80. Tentativa longa segue RF-78, com backoff limitado a 24 h. Oferta individual segue RF-18 e RF-40.

### Opções de execução

O worker é um binário que **roda até não haver loja vencida e sai**. O mesmo binário serve para qualquer opção.

| Opção | Custo | Cabe 1–2 h por tentativa? | Risco | Veredito |
| --- | --- | --- | --- | --- |
| **Render Cron Job** | Cobrança por segundo; mínimo de US$ 1/mês; exemplo de US$ 0,00016/min **[S, documentos antigos]** | Limite máximo de duração **[NC]** | Precisa de meio de pagamento | **Recomendada [prov.]** |
| **Render Background Worker** | Cerca de US$ 7/mês **[S]** | Sim | Maior custo | Plano B simples |
| **GitHub Actions, repo privado, 2-core** | US$ 12 inclusos ≈ 2.000 min/mês **[E]** = **2,8 min/h** | Até 6 h **[E]**, mas 33 tentativas de 1 h esgotam o mês | Atrasos e descarte **[E]**; termos | **Inviável** para hora em hora |
| **GitHub Actions, `ubuntu-slim`** | ≈ 6.000 min/mês **[E]** = 8,3 min/h | **Não: limite de 15 min [E]** | Viola RF-76 e RF-77 | **Inviável** |
| **GitHub Actions, repo público** | Grátis **[E]** | Até 6 h | Código exposto; termos restringem uso não relacionado **[E]**; desativa após 60 dias sem atividade **[E]**; atrasos | Só se aceitar abrir o código |
| **Oracle Always Free** | Grátis; exige cartão **[S]** | Sim | Instância ociosa pode ser recolhida; cotas mudaram **[S, NC]**; manter servidor contraria DA | Plano C |
| **Render Web Free como worker** | — | Não | Dorme, reinicia; manter acordado é abuso **[E: fórum]** | **Rejeitada** |

**Implementado em M4** (`backend/crates/worker`, `montae_db::queue`, `montae_core::lifecycle::schedule`): a fila é a tabela `stores`, como acima; a trava global é `pg_try_advisory_lock` numa conexão fora do pool; cada busca roda numa thread própria e é cancelada no limite (1 h, ou 2 h com até duas lojas problemáticas e nenhuma saudável esperando); a agenda segue RF-01 e RF-76 a RF-80, com C-01, C-14 e C-15 provisórios. Operação, custos e limitações: `docs/process/WORKER.md`. **O registro de adaptadores de produção está vazio**: a auditoria das fontes (`docs/fontes/FONTES_E_AFILIADOS.md`) não encontrou nenhuma API ou feed oficial já utilizável.

Atualização de 04/11/2026 da documentação do Render: cron job com cobrança por segundo, **mínimo de US$ 1/mês**, no máximo uma execução ativa por vez e interrupção após 12 h **[E]**. Isso confirma o Render Cron Job como opção recomendada, cerca de R$ 6/mês quando houver fonte.

**Não existe opção grátis, confiável e privada** que cumpra RF-01, RF-76 e RF-77 ao mesmo tempo. **Teto decidido (C-10, 02/11/2026): R$ 50/mês para toda a infraestrutura, incluindo banco, worker e monitoramento.** A opção de M4 precisa caber nele. Se a coleta a cada hora não couber, as alternativas e seus impactos voltam ao proprietário antes de qualquer mudança em RF-01.

## 8. Publicação incremental (RF-89, PT-03)

1. **Pré-validação do lote por fonte:** esquema, moeda, proporção de itens ausentes e distribuição de preços. Lote suspeito de defeito **não marca ofertas como esgotadas** e conta como falha da loja.
2. **Commit por oferta ou produto:** na mesma transação, `offers`, `offer_events`, `price_points`, `catalog_changes` e `outbox`. Ninguém vê uma oferta alterada sem o histórico correspondente.
3. **API:** a cada busca, um único `Arc` do início ao fim. **Sem resposta com estados mistos.**
4. **Propagação:** com tráfego, verificação em segundo plano de `max(catalog_changes.seq)` a cada 60 s, sem bloquear a requisição [prov.]. Sem tráfego, nada acontece. Ao acordar, carrega o estado atual.
5. **Banco fora do ar:** segue com o último modelo. A regra de 6 h continua valendo, porque a API calcula a idade pelo relógio.
6. **Determinismo:** a resposta traz `catalog_version` (aditivo). Mudou entre páginas: o frontend reinicia a paginação. Determinismo vale por versão + instante.
7. **Alternativas (RF-06) e escolha da oferta principal:** calculadas ao construir o modelo de leitura, não em cada combinação.

**Fallback de arquivo:** sem `DATABASE_URL`, tudo segue por `data/catalog.json`, preservando a operação atual até a virada.

**Implementado em M3:** itens 2 a 6; no item 2, a transação grava oferta, eventos, ponto do dia e revisão (o `outbox` entra em M9). A publicação usa `catalog_info.revision` no lugar de `catalog_changes` (seção 4). A API espera até 20 s pela primeira carga antes de abrir a porta; sem resposta, sobe com o catálogo `unavailable` e tenta de novo a cada 10 s. Ela nunca migra o banco: confere as migrações aplicadas e recusa um banco desatualizado. Oferta não publicada não chega à API nem ao motor (RF-17, RF-39, RF-81); mostrá-la com aviso fica para M13. O item 1 (pré-validação do lote) e o item 7 (oferta principal pela menor válida) continuam para M5 e M11.

## 9. Banco: como escolher (RF-73)

| Critério | Neon Free **[E]** | Supabase Free **[E]** |
| --- | --- | --- |
| Armazenamento | 1 GB | 500 MB |
| Computação | 100 CU-h/mês; ≈ 400 h a 0,25 CU; **suspensa ao esgotar** | CPU compartilhada, 500 MB RAM; não diz se há medição **[NC]** |
| Suspensão | Após 5 min, não desativável | Pausa após 1 semana sem atividade; a coleta horária deve evitar isso **[NC: definição de atividade]** |
| Egress | 5 GB | 5 GB + 5 GB em cache |
| Restauração | 6 h | PITR só pago |
| Conexão a partir do Render | Sem restrição identificada | Direta é IPv6; pooler compartilhado é IPv4, modo sessão recomendado |
| Limite de conexões no plano | **[NC]** | **[NC]** |

**Consumo estimado do Neon com coleta horária:** `720 × (d + 5 min) × 0,25 CU`.

| Duração média da execução | Consumo do worker | Sobra para API, de 100 CU-h |
| --- | --- | --- |
| 5 min | 30 CU-h | 70 CU-h ≈ 9 h/dia acordado |
| 15 min | 60 CU-h | 40 CU-h ≈ 5 h/dia |
| 30 min | 105 CU-h | **Estoura sozinho** |
| Sempre ligado | 182 CU-h | **Estoura** |

**Leitura preliminar [prov.]:** Neon tem mais espaço; o risco é a cota de computação, que ao esgotar **para o banco**. Supabase tem menos espaço, sem cota de computação publicada no plano gratuito, então parece mais adequado a uma API com tráfego. **A decisão fica para M2,** com teste real: latência fria, conexões a partir do Render, consumo em 72 h de coleta simulada e restauração de backup.

**Comparativo e escolha provisória (Supabase Free), com os limites oficiais de 02/11/2026:** `docs/db/PROVEDOR_BANCO.md`. A medição real depende de contas do proprietário.

**Backup:** nenhum dos dois planos oferece retenção longa. `pg_dump` diário, cifrado, guardado fora do provedor, com restauração ensaiada. Sem isso, a retenção indefinida de RF-21 é só uma intenção.

## 10. Regras por domínio

### Histórico (RF-20 a 31, PT-07)

- Ponto em `price_points` só quando o preço muda (RF-27). No mesmo dia, primeiro e último (RF-28, P-04).
- Indisponibilidade é evento, nunca preço, e interrompe a linha (RF-29). Retorno retoma (RF-30).
- Preço suspeito não entra na linha até ser confirmado.
- Produto descontinuado continua consultável; a oferta antiga nunca aparece como atual (RF-22, PT-07).
- Consulta pública, sem conta (RF-23). Por ser pública e pesada, usa agregado e cache, sem acordar o banco a cada visita.

**Implementado em M3:** gravação (importação e `record_observation`), consulta (`GET /api/v1/catalog/components/{id}/price-history`) e séries do gráfico (`montae_core::lifecycle::history::build`), com o dia civil de São Paulo calculado pelo PostgreSQL. O histórico de um componente fica em memória por revisão do catálogo. O gráfico na tela é M13.

### Deduplicação (RF-84 a 88, PT-06)

- **Entre lojas:** união automática só com GTIN ou MPN exato e marca coerente. **Sem identificador, ficam separados** (RF-85).
- **Na mesma loja:** escolhe pelo score de RF-87. Empate próximo favorece o mais barato com preço válido (RF-88).
- **Estabilidade:** histerese para o anúncio principal não alternar a cada hora quando o preço oscila.
- **Reversível:** toda união é por `listing`, e o histórico fica por oferta. Desfazer uma união não perde dados.
- **Teste de precisão:** conjunto rotulado real. O limiar é escolhido pela **precisão**, porque união errada é pior que duplicata (B8 já mostrou isso). Fixture de teste não entra no catálogo.

### Confiabilidade (RF-34 a 36, P-06)

Entradas candidatas: taxa de sucesso recente, atraso da fonte, completude e taxa de suspeitas. Recalculada ao fim de cada tentativa. Ajuste do administrador tem precedência visível e fica auditado.

### Notificações (RF-10 a 19, 31; depende de C-08)

- Cada mudança gera um evento → casa com `watches` → grava em `notifications` + `outbox`, conforme preferências.
- Evento de orçamento (RF-10): reavalia só montagens salvas que contêm o componente alterado.
- Imediata ou resumo diário/semanal (RF-15), processados pelo próprio worker, que é hora em hora.
- Falha de canal não bloqueia a coleta. Provedor de e-mail: **a selecionar, com limites verificados.** Web Push usa padrão aberto, com `service worker` (sem provedor pago).
- Volume depende de tráfego, a ser dimensionado em M12.

### Administração e segurança (RF-41 a 70)

Conforme a observação do proprietário, a implementação fica no mínimo necessário:

- Senha com hash forte e TOTP obrigatório. 5 códigos de recuperação de uso único, guardados como hash.
- Bloqueio: 5 falhas → 15 min, 30, 60, 120… até 24 h (RF-51 a 55), guardado no banco.
- Alertas por `outbox` (RF-57, 58). Contatos e recuperação em etapas (RF-60 a 68).
- Detecção automática de invasão (RF-70): combinação simples de falhas, novo dispositivo e alteração sensível. **Localização por IP depende de base externa,** e a ação depende de C-09.
- O painel administrativo é rota separada, sem indexação, sem nada que ofereça edição de preço ou estoque (RF-42).
- API só leitura para consumo público; usuários de banco separados para `api` e `worker`.

## 11. Observabilidade e recuperação (PT-10, CA-10)

| Sinal | Origem | Alerta quando |
| --- | --- | --- |
| Worker parado | Vigia externo lê "última execução" | Sem execução há mais de 2 h |
| Fila atrasada | `queue_lag` | Acima de 90 min |
| Loja suspensa | `stores` | A cada suspensão e retorno |
| Recuperação esgotada | `store_attempts` | Dia seguinte sem sucesso |
| Zero recomendações | Consulta de referência na API | Nenhuma recomendação nos orçamentos de referência (corrige A-08 da auditoria) |
| Cota do banco | Métrica do provedor ou tamanho | 70% |
| Backup | Job diário | Falha ou mais de 26 h |

**O vigia precisa ser independente do worker,** senão a falha mais grave fica muda. Monitorar o site a menos de 15 min mantém a instância do Render acordada; o que conta é consultar o **estado do banco**, e não pingar o site, para não abusar do plano gratuito.

**Recuperação automática:** lease expira e tentativa é retomada; loja volta sozinha (RF-38); oferta é revalidada (RF-39, 40); a API recarrega depois de reiniciar.

## 12. Integrações: situação verificada (PT-09)

**Nenhuma loja está integrada.** Cada fonte só avança com: documento oficial lido, termos arquivados, credencial real, amostra real inspecionada.

| Fonte | Confirmado | Não confirmado | Situação |
| --- | --- | --- | --- |
| KaBuM! via Awin | Programa, comissão, regra de mesma sessão **[E]** | **Existência de feed**; aceitação de comparador; sentido de "search" | Candidata 1; cadastrar |
| Awin (geral) | Feeds com lista e data de atualização; preço e link **[E]** | Campo de estoque; termos de uso; cadência real | Avaliar com credencial |
| Amazon | PA-API 5 substituída pela Creators API **[E]** | Elegibilidade; Brasil; sobre 10 vendas, só fonte secundária | Bloqueada |
| Mercado Livre | Relatos de 403 na busca pública desde 2026 **[S]** | Política oficial | Testar com credencial |
| Shopee | GraphQL para afiliados, só em fontes de terceiros **[S]** | Documentação oficial | Avaliar depois |
| Terabyte, Pichau | Nada oficial sobre feed | Tudo | Consultar |

Se a fonte não fornecer um campo (RF-33), ele fica desconhecido e é exibido como ausente (RF-34).

## 13. Estratégia de testes

| Alvo | Como |
| --- | --- |
| Máquinas de estado | Função pura sobre (estado, evento, relógio); tabela cobrindo cada RF; clock simulado |
| Reinicialização | Matar o worker em cada ponto de escrita; conferir estado e ausência de duplicatas |
| Fila | Simulador com lojas lentas, travadas e falhando; mede rodada, atraso e cumprimento de RF-76 a 80 |
| Publicação | Busca concorrente durante aplicação de mudanças; nenhuma resposta mista |
| Histórico | Propriedades de RF-27 a 30 |
| Deduplicação | Conjunto rotulado; medir precisão; casos incertos ficam separados |
| Motor | Poda × exaustiva, ordem do arquivo irrelevante, neutralidade de afiliado |
| Segurança | Tabela de RF-51 a 57; fluxo completo de recuperação |
| Autonomia | **Execução contínua de 30 dias sem intervenção** (M15) |

Fontes falsas de teste existem **só em fixtures de teste,** sem nunca alcançar o catálogo.

## 14. Fontes

[Render Free](https://render.com/docs/free) · [Render Cron Jobs](https://render.com/docs/cronjobs) · [Render: tarefas agendadas](https://render.com/articles/how-render-handles-scheduled-tasks) · [Neon Plans](https://neon.com/docs/introduction/plans) · [Supabase pricing](https://supabase.com/pricing) · [Supabase billing](https://supabase.com/docs/guides/platform/billing-on-supabase) · [Supabase conexões](https://supabase.com/docs/guides/database/connecting-to-postgres) · [PostgreSQL SELECT](https://www.postgresql.org/docs/current/sql-select.html) · [GitHub limits](https://docs.github.com/en/actions/reference/limits) · [GitHub billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions) · [GitHub runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) · [GitHub terms](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features) · [Awin feeds](https://help.awin.com/developers/docs/product-feed-publisher-guide-intro) · [KaBuM! na Awin](https://ui.awin.com/merchant-profile/17729) · [Amazon Creators API](https://affiliate-program.amazon.com/creatorsapi/docs/en-us/paapiv5-deprecation)
