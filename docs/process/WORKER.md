# Worker de coleta (M4)

**Data:** 03/11/2026 · **Situação:** implementado e testado contra o PostgreSQL com adaptadores de teste. **A coleta
automática não está operacional:** nenhuma fonte oficial foi autorizada (`docs/fontes/FONTES_E_AFILIADOS.md`), o binário
não tem adaptador registrado e nenhuma loja tem coleta ligada. Nada foi implantado.

## 1. O que ele faz

`montae-worker` é um processo separado da API (RF-74), no crate `backend/crates/worker`. Cada ciclo:

1. pega a trava global no PostgreSQL (`pg_try_advisory_lock`); um segundo worker sai sem agir (RF-75);
2. recupera tentativas abandonadas (lease vencido) como `interrupted`, que não contam como falha da loja;
3. processa as lojas vencidas **uma por vez**: reivindica a loja com lease (`FOR UPDATE SKIP LOCKED`), pede à fonte
   todas as ofertas dela (RF-83), valida cada item e grava cada observação numa transação própria, que a API publica
   sem esperar as outras lojas (RF-89);
4. encerra a tentativa: situação da loja, próxima tentativa e liberação do lease, numa transação.

As regras são as do núcleo, sem cópia: `montae_core::lifecycle::offer` (preço suspeito, indisponibilidade, histórico),
`store` (suspensão e recuperação), `schedule` (agenda) e `collect` (validação do item).

## 2. A fila no banco

A fila é a tabela `stores`; cada tentativa fica em `store_attempts`; itens problemáticos, em `collection_issues`; a
situação do worker, em `worker_status`.

| Estado pedido | Onde está |
| --- | --- |
| Loja aguardando processamento | `adapter` definido, `next_attempt_at <= now()`, sem lease válido |
| Loja em processamento | `lease_until > now()` e uma tentativa `running` (índice único: no máximo uma por loja) |
| Tentativa concluída com sucesso ou falha | `store_attempts.outcome` (`success`, `failure`, `timeout`, `interrupted`) e `stores.last_attempt_outcome` |
| Loja aguardando nova tentativa | `consecutive_failures > 0` e `next_attempt_at` no futuro |
| Loja suspensa | `stores.status = 'suspended'` |
| Próxima execução | `stores.next_attempt_at` |
| Falhas seguidas | `stores.consecutive_failures` |
| Última execução e duração | `stores.last_attempt_at`, `last_attempt_duration_ms` |
| Contagens da tentativa | `offers_read`, `offers_verified`, `offers_updated`, `offers_rejected`, `offers_suspected`, `offers_reactivated`, `offers_not_found`, `offers_unmatched` |

## 3. Regras de agenda e de tempo

Valores de `SchedulePolicy::SPECIFIED`. **Provisórios onde a decisão do proprietário falta** (C-01, C-14, C-15).

| Situação | Próxima tentativa | Origem |
| --- | --- | --- |
| Sucesso | 1 hora depois | RF-01 |
| Loja em recuperação | 1 hora depois, revalidando as pendentes | RF-40 |
| Falha, com outras lojas na fila | 15 min depois: fim da fila e intervalo mínimo entre falhas contadas | RF-80; C-14, provisório |
| Falha, loja sozinha na fila | 2 horas depois | RF-80 |
| 3ª falha seguida em diante | 24 horas depois ("próximo dia", interpretação provisória) e loja suspensa | RF-37, RF-80 |
| Tentativa interrompida pelo worker | Na hora | Arquitetura, seção 7 |
| Tentativa que bateu no limite estendido | 2 h, 4 h, 8 h, 16 h, até 24 h | RF-78; C-15, provisório |

**Limite de cada tentativa:** 1 hora (RF-76). Loja problemática pode insistir até 2 horas (RF-77) só quando nenhuma
loja saudável espera e há no máximo duas problemáticas na fila (C-01, provisório). Lojas saudáveis vão antes das
problemáticas.

**Timeout real:** a busca roda numa thread própria, com runtime próprio. No limite, o worker manda cancelar e o futuro
da busca é descartado; uma busca assíncrona para no próximo `.await`. Um adaptador que prenda a thread não é
cancelável no meio, mas o worker não espera por ele: registra `timeout` e segue. Os dois casos têm teste.

**Lote vazio** para uma loja com ofertas é falha da fonte (`invalid_response`), e nada muda nas ofertas: um feed vazio
não marca nada como esgotado.

## 4. Validação de cada item

Em ordem: origem oficial (API ou feed), correspondência com uma oferta da loja (id na fonte ou URL; ambígua é recusada),
preço inteiro positivo em centavos, moeda presente, conhecida e igual à da oferta, data da leitura presente; depois, as
regras de preço suspeito, que esperam a decisão C-05 do proprietário. O que falha vira linha em `collection_issues`, com
o motivo e o valor como veio:

`origin_not_official`, `missing_price`, `invalid_price`, `missing_currency`, `unknown_currency`, `currency_mismatch`,
`missing_observed_at`, `observed_in_future`, `conflicting_observation`, `older_than_recorded`, `invalid_item`,
`source_not_found`, `absent_from_batch`, `no_matching_offer`, `ambiguous_match`.

Estoque ausente continua desconhecido (RF-03). Oferta que a fonte não trouxe mantém o dado anterior, que vence pelo
relógio: 6 horas para fonte oficial (RF-02), 7 dias para coleta manual (C-02).

**Limiar provisório de preço suspeito (C-05):** queda de 50% ou alta de 100%; volta com preço normal ou com 3
verificações iguais, a 1 hora uma da outra. Configurável sem mudar código, e sempre registrado nos logs como provisório:
`MONTAE_SUSPECT_DROP_PERCENT`, `MONTAE_SUSPECT_RISE_PERCENT`, `MONTAE_SUSPECT_CONFIRMATIONS`,
`MONTAE_SUSPECT_RECHECK_MINUTES`. Cada evento `suspected` guarda o preço aceito no momento (`reference_price_cents`).
Para medir falsos positivos (suspeita depois confirmada, isto é, mudança real):

```sql
SELECT s.offer_id, s.reference_price_cents, s.price_cents AS suspeito, s.occurred_at,
       r.price_cents AS aceito_depois, r.occurred_at AS em
FROM offer_events s
LEFT JOIN LATERAL (SELECT price_cents, occurred_at FROM offer_events
                   WHERE offer_id = s.offer_id AND kind = 'reactivated' AND occurred_at > s.occurred_at
                   ORDER BY occurred_at LIMIT 1) r ON TRUE
WHERE s.kind = 'suspected' ORDER BY s.occurred_at DESC;
```

## 5. Adaptadores

Contrato em `backend/crates/worker/src/adapter.rs`: identificar a fonte (`key`), declarar a origem (`Api` ou `Feed`),
receber as ofertas da loja e devolver, por item, preço e moeda como vieram, estoque, identificadores, ou "não
encontrado", ou "malformado"; e, para a fonte inteira, falha temporária, permanente ou resposta inválida.

**Registro de produção vazio.** `Registry::authorized()` não tem nenhum adaptador, e `montae-worker assign` recusa ligar
uma loja a adaptador que não esteja no binário. Os adaptadores de teste (`crates/worker/tests/common`) existem só nos
testes.

Para ligar uma fonte real (M8), com aprovação do proprietário:

1. documento oficial, termos e credencial arquivados (`docs/fontes/`);
2. adaptador novo, testado com amostra real anonimizada, fora do catálogo;
3. registro em `Registry::authorized()`, revisão e deploy;
4. `montae-worker assign <loja> <adaptador>` e, se a fonte usar SKU, `external_id` nas ofertas.

## 6. Operação

```bash
make worker-run      # um ciclo e sai (para um agendador)
make worker-serve    # contínuo, até Ctrl+C ou SIGTERM
make worker-status   # fila, lojas e worker; sai com 1 se a fila atrasar mais de 90 min ou o worker parar
```

Variáveis: `DATABASE_URL` (conexão direta ou modo sessão do pooler: a trava é de sessão),
`MONTAE_WORKER_ID`, `MONTAE_WORKER_LEASE_SECONDS` (padrão 300; renovado a cada terço),
`MONTAE_WORKER_MAX_LAG_MINUTES` (padrão 90, ARCHITECTURE.md seção 6) e as de C-05 acima.

**Logs** estruturados no stderr, sem credencial nem URL de conexão: `coleta iniciada` (loja, tentativa, adaptador,
limite, falhas) e `coleta encerrada` (resultado, duração, lidas, verificadas, atualizadas, recusadas, suspeitas,
reativadas, não encontradas, sem correspondência, situação da loja, próxima tentativa). Suspensão de loja e recuperação
de tentativa abandonada saem como aviso.

**Fila parada ou atrasada:** `montae-worker status` (código de saída 1) ou, no banco,
`SELECT now() - min(next_attempt_at) FROM stores WHERE adapter IS NOT NULL` e
`SELECT now() - heartbeat_at FROM worker_status`. O alerta automático é M9.

## 7. Onde rodar e quanto custa

O worker roda até não haver loja vencida e sai, então serve a qualquer agendador. Nenhuma opção foi contratada.

| Opção | Custo | Encaixe | Situação |
| --- | --- | --- | --- |
| **Render Cron Job** a cada hora, `montae-worker run` | Cobrança por segundo, **mínimo de US$ 1/mês por cron job**; no máximo uma execução ativa por vez; execução interrompida após 12 h [E: documentação do Render] | Cumpre RF-01, RF-75 e os limites de 1 e 2 horas | **Recomendada** quando houver fonte: cerca de R$ 6/mês com o câmbio conservador de `PROVEDOR_BANCO.md`. Preço por minuto da instância não confirmado [NC] |
| Render Background Worker com `serve` | Cerca de US$ 7/mês [S] | Contínuo | Plano B; ocuparia boa parte do teto de R$ 50 |
| GitHub Actions agendado | Cota inclusa de cerca de 2.000 min/mês no repositório privado, dividida com o CI | Atrasos e descarte de execuções agendadas; 1.440 min/mês só de coleta | Inviável junto com o CI |
| Render Free (Web Service) | — | Dorme sem tráfego; manter acordado é abuso | Rejeitada |

**Custo real hoje: R$ 0.** Não há fonte para coletar, então implantar o worker agora só geraria custo. Com o banco no
Supabase Free e o worker no Render Cron Job, a estimativa é de cerca de R$ 6/mês para toda a infraestrutura, dentro do
teto de R$ 50 (C-10).

## 8. Limitações

- Nenhuma coleta real: só adaptadores de teste.
- Correspondência só por id na fonte ou URL; produto novo da fonte vira `no_matching_offer` (correspondência automática
  é M7).
- A revisão administrativa de RF-41 (3 falhas de uma oferta) fica para M10 (C-06).
- Avisos ao usuário (RF-17, RF-19) e alertas ao responsável (PT-10) são M12 e M9.
- Retenção de `collection_issues` e `store_attempts` não definida; o volume é pequeno até haver fontes.
