//! Fila de coleta persistente (M4; RF-74 a RF-80, PT-02, CA-08).
//!
//! A fila é a tabela `stores`: uma loja com adaptador vence em `next_attempt_at` e é reivindicada por um
//! lease (`lease_token`, `lease_until`). Nada fica só em memória:
//!
//! - **aquisição atômica:** `FOR UPDATE SKIP LOCKED` escolhe uma loja vencida e livre, e a mesma transação
//!   grava o lease e abre a tentativa. Dois workers nunca pegam a mesma loja; um índice único impede duas
//!   tentativas em andamento na mesma loja, venha de onde vier a segunda;
//! - **recuperação:** lease vencido significa worker que morreu ou travou. A tentativa dele vira
//!   `interrupted`, que não conta como falha da loja, e a loja volta a ser reivindicável;
//! - **encerramento:** só quem ainda tem o lease encerra a tentativa, e o resultado da loja, a próxima
//!   tentativa e a liberação do lease saem numa transação só.
//!
//! As regras (situação da loja, agenda, limites) são as de `montae_core::lifecycle`.

use std::time::Duration;

use montae_core::domain::enums::Currency;
use montae_core::lifecycle::schedule::{
    Finished, QueueView, SchedulePolicy, attempt_limit, next_attempt,
};
use montae_core::lifecycle::store::{AttemptOutcome, StoreState, StoreStatus};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::lifecycle::{AttemptReport, count, now, settle_store, write_store_state};
use crate::offers::StoreRecord;
use crate::{DbError, instant, micros};

fn duration_micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

fn at(micros: i64) -> OffsetDateTime {
    instant(micros).expect("instante calculado a partir do relógio do banco")
}

/// Uma loja reivindicada por este worker, com a tentativa aberta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub store_id: i64,
    pub store_name: String,
    pub adapter: String,
    /// Prova de posse do lease; só quem a tem encerra a tentativa.
    pub lease_token: String,
    pub attempt_id: i64,
    pub state: StoreState,
    pub long_attempt_streak: u32,
    /// A fila no momento da reivindicação, sem a própria loja.
    pub queue: QueueView,
    /// Limite desta tentativa (RF-76, RF-77), em microssegundos.
    pub attempt_limit: i64,
    pub started_at: i64,
}

impl Claim {
    /// A tentativa usou o limite estendido de RF-77.
    pub fn is_long(&self, policy: &SchedulePolicy) -> bool {
        self.attempt_limit > policy.attempt_limit
    }
}

async fn queue_view(
    conn: &mut PgConnection,
    adapters: &[String],
    store_id: i64,
) -> Result<QueueView, DbError> {
    let row = sqlx::query!(
        r#"SELECT count(*) AS "due!", count(*) FILTER (WHERE consecutive_failures = 0) AS "healthy!"
           FROM stores
           WHERE adapter = ANY($1) AND id <> $2 AND (next_attempt_at IS NULL OR next_attempt_at <= now())"#,
        adapters,
        store_id
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(QueueView {
        other_due: usize::try_from(row.due).unwrap_or(0),
        other_due_healthy: usize::try_from(row.healthy).unwrap_or(0),
    })
}

/// Marca como `interrupted` as tentativas em andamento cujo lease venceu ou foi tomado por outro worker, e
/// libera os leases vencidos. Devolve quantas tentativas foram recuperadas. Uma interrupção não conta como
/// falha da loja: a causa foi o worker.
pub async fn recover_abandoned(pool: &PgPool) -> Result<u64, DbError> {
    let mut tx = pool.begin().await?;
    let recovered = sqlx::query_scalar!(
        "UPDATE store_attempts a \
         SET outcome = 'interrupted', finished_at = GREATEST(now(), a.started_at), \
             error_kind = 'lease_expired', \
             error_detail = 'o worker que coletava esta loja parou antes de terminar' \
         FROM stores s \
         WHERE a.store_id = s.id AND a.outcome = 'running' \
           AND (s.lease_until IS NULL OR s.lease_until < now() \
                OR s.lease_token IS DISTINCT FROM a.lease_token) \
         RETURNING a.store_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    if !recovered.is_empty() {
        sqlx::query!(
            "UPDATE stores SET last_attempt_outcome = 'interrupted' WHERE id = ANY($1)",
            &recovered
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!(
        "UPDATE stores SET lease_token = NULL, lease_until = NULL \
         WHERE lease_until IS NOT NULL AND lease_until < now()"
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(recovered.len() as u64)
}

/// Reivindica a próxima loja vencida entre as que têm um dos `adapters`, abre a tentativa e devolve a
/// posse. Ordem (C-01, provisório): lojas saudáveis antes das problemáticas; entre elas, a que venceu há
/// mais tempo. `None` se nada venceu.
pub async fn claim_next(
    pool: &PgPool,
    adapters: &[String],
    worker_id: &str,
    lease: Duration,
    policy: &SchedulePolicy,
) -> Result<Option<Claim>, DbError> {
    let mut tx = pool.begin().await?;
    let Some(row) = sqlx::query!(
        "SELECT id, name, adapter AS \"adapter!\", status, consecutive_failures, suspended_at, \
                revalidation_cutoff, last_success_at, long_attempt_streak \
         FROM stores \
         WHERE adapter = ANY($1) AND (next_attempt_at IS NULL OR next_attempt_at <= now()) \
           AND (lease_until IS NULL OR lease_until < now()) \
         ORDER BY consecutive_failures > 0, next_attempt_at NULLS FIRST, id \
         FOR UPDATE SKIP LOCKED LIMIT 1",
        adapters
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        tx.commit().await?;
        return Ok(None);
    };
    let clock = now(&mut tx).await?;
    let state = StoreRecord {
        id: row.id,
        name: row.name.clone(),
        status: row.status,
        consecutive_failures: row.consecutive_failures,
        suspended_at: row.suspended_at,
        revalidation_cutoff: row.revalidation_cutoff,
        last_success_at: row.last_success_at,
    }
    .state()?;
    // Tentativa anterior presa (lease vencido): interrompida, não conta como falha.
    sqlx::query!(
        "UPDATE store_attempts SET outcome = 'interrupted', finished_at = GREATEST(now(), started_at), \
         error_kind = 'lease_expired', \
         error_detail = 'o worker que coletava esta loja parou antes de terminar' \
         WHERE store_id = $1 AND outcome = 'running'",
        row.id
    )
    .execute(&mut *tx)
    .await?;
    let queue = queue_view(&mut tx, adapters, row.id).await?;
    let limit = attempt_limit(policy, &state, queue);
    let token = sqlx::query_scalar!(
        r#"UPDATE stores SET lease_token = gen_random_uuid(), lease_until = $2
           WHERE id = $1 RETURNING lease_token::text AS "token!""#,
        row.id,
        at(clock.saturating_add(duration_micros(lease)))
    )
    .fetch_one(&mut *tx)
    .await?;
    let attempt_id = sqlx::query_scalar!(
        "INSERT INTO store_attempts (store_id, started_at, worker_id, lease_token, deadline_at) \
         VALUES ($1, $2, $3, $4::text::uuid, $5) RETURNING id",
        row.id,
        at(clock),
        worker_id,
        token,
        at(clock.saturating_add(limit)),
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(Claim {
        store_id: row.id,
        store_name: row.name,
        adapter: row.adapter,
        lease_token: token,
        attempt_id,
        state,
        long_attempt_streak: u32::try_from(row.long_attempt_streak).unwrap_or(0),
        queue,
        attempt_limit: limit,
        started_at: clock,
    }))
}

/// Estende o lease enquanto a coleta continua. `false` se ele já não é deste worker: quem chama deve
/// parar de escrever pela loja.
pub async fn renew_lease(pool: &PgPool, claim: &Claim, lease: Duration) -> Result<bool, DbError> {
    let renewed = sqlx::query_scalar!(
        "UPDATE stores SET lease_until = now() + make_interval(secs => $3::float8) \
         WHERE id = $1 AND lease_token = $2::text::uuid RETURNING id",
        claim.store_id,
        claim.lease_token,
        lease.as_secs_f64(),
    )
    .fetch_optional(pool)
    .await?;
    Ok(renewed.is_some())
}

/// Uma oferta da loja que a fonte deve confirmar (RF-83: todas, inclusive as que não mudaram).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueOffer {
    pub offer_id: i64,
    pub component_id: String,
    pub external_id: Option<String>,
    pub url: Option<String>,
    pub currency: Currency,
}

/// Ofertas da loja ainda no catálogo, na ordem do catálogo. As que saíram não são pedidas à fonte: a volta
/// ao catálogo é decisão de quem cuida dele, não da coleta.
pub async fn store_offers(pool: &PgPool, store_id: i64) -> Result<Vec<QueueOffer>, DbError> {
    sqlx::query!(
        "SELECT id, component_id, external_id, url, currency FROM offers \
         WHERE store_id = $1 AND removed_at IS NULL ORDER BY catalog_position, id",
        store_id
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| {
        Ok(QueueOffer {
            offer_id: row.id,
            component_id: row.component_id,
            external_id: row.external_id,
            url: row.url,
            currency: Currency::parse(&row.currency).ok_or_else(|| {
                DbError::Catalog(format!("moeda desconhecida na oferta {}", row.id))
            })?,
        })
    })
    .collect()
}

/// Tipo de um item da fonte que não virou observação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    /// Recusado na validação.
    Rejected,
    /// Oferta pedida que a fonte não trouxe (RF-16): o dado anterior fica e vence pelo relógio.
    NotFound,
    /// Item da fonte sem oferta correspondente no catálogo (a correspondência automática é M7).
    Unmatched,
}

impl IssueKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rejected => "rejected",
            Self::NotFound => "not_found",
            Self::Unmatched => "unmatched",
        }
    }
}

/// Um item da fonte que não virou observação, com o valor como veio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub offer_id: Option<i64>,
    pub external_ref: Option<String>,
    pub kind: IssueKind,
    pub reason: String,
    pub detail: Option<String>,
    pub price_cents: Option<i64>,
    pub currency: Option<String>,
    pub observed_at: Option<i64>,
}

/// Grava os itens problemáticos da tentativa de uma vez.
pub async fn record_issues(pool: &PgPool, claim: &Claim, issues: &[Issue]) -> Result<(), DbError> {
    if issues.is_empty() {
        return Ok(());
    }
    let offers: Vec<Option<i64>> = issues.iter().map(|issue| issue.offer_id).collect();
    let refs: Vec<Option<String>> = issues
        .iter()
        .map(|issue| issue.external_ref.clone())
        .collect();
    let kinds: Vec<String> = issues
        .iter()
        .map(|issue| issue.kind.as_str().to_owned())
        .collect();
    let reasons: Vec<String> = issues.iter().map(|issue| issue.reason.clone()).collect();
    let details: Vec<Option<String>> = issues.iter().map(|issue| issue.detail.clone()).collect();
    let prices: Vec<Option<i64>> = issues.iter().map(|issue| issue.price_cents).collect();
    let currencies: Vec<Option<String>> =
        issues.iter().map(|issue| issue.currency.clone()).collect();
    let times: Vec<Option<OffsetDateTime>> = issues
        .iter()
        .map(|issue| issue.observed_at.and_then(instant))
        .collect();
    sqlx::query!(
        "INSERT INTO collection_issues (attempt_id, store_id, offer_id, external_ref, kind, reason, \
                                        detail, price_cents, currency, observed_at) \
         SELECT $1, $2, * FROM UNNEST($3::int8[], $4::text[], $5::text[], $6::text[], $7::text[], \
                                      $8::int8[], $9::text[], $10::timestamptz[])",
        claim.attempt_id,
        claim.store_id,
        &offers as &[Option<i64>],
        &refs as &[Option<String>],
        &kinds,
        &reasons,
        &details as &[Option<String>],
        &prices as &[Option<i64>],
        &currencies as &[Option<String>],
        &times as &[Option<OffsetDateTime>],
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Como a tentativa terminou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finish {
    pub outcome: AttemptOutcome,
    pub report: AttemptReport,
    /// A tentativa foi interrompida pelo limite estendido (RF-77, RF-78).
    pub hit_long_limit: bool,
}

/// Resultado do encerramento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settled {
    pub state: StoreState,
    pub next_attempt_at: i64,
    pub duration: i64,
}

/// Encerra a tentativa: grava o resultado e as contagens, aplica a situação da loja (RF-37 a RF-40),
/// agenda a próxima tentativa (RF-01, RF-76 a RF-80) e libera o lease, numa transação só. `None` se o
/// lease já não era deste worker: outro processo assumiu a loja, e nada é gravado sobre ela.
pub async fn finish(
    pool: &PgPool,
    claim: &Claim,
    finish: &Finish,
    adapters: &[String],
    policy: &SchedulePolicy,
) -> Result<Option<Settled>, DbError> {
    let mut tx = pool.begin().await?;
    let clock = now(&mut tx).await?;
    let owned = sqlx::query!(
        "SELECT id, name, status, consecutive_failures, suspended_at, revalidation_cutoff, \
                last_success_at, long_attempt_streak \
         FROM stores WHERE id = $1 AND lease_token = $2::text::uuid FOR UPDATE",
        claim.store_id,
        claim.lease_token
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = owned else {
        // Lease perdido: a tentativa, se ainda estiver aberta, foi abandonada por este worker.
        sqlx::query!(
            "UPDATE store_attempts SET outcome = 'interrupted', finished_at = now(), \
             error_kind = 'lease_lost' WHERE id = $1 AND outcome = 'running'",
            claim.attempt_id
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(None);
    };
    let current = StoreRecord {
        id: row.id,
        name: row.name,
        status: row.status,
        consecutive_failures: row.consecutive_failures,
        suspended_at: row.suspended_at,
        revalidation_cutoff: row.revalidation_cutoff,
        last_success_at: row.last_success_at,
    }
    .state()?;
    let state = settle_store(&mut tx, claim.store_id, &current, finish.outcome, clock).await?;
    let streak = match finish.outcome {
        AttemptOutcome::Success => 0,
        _ if finish.hit_long_limit => u32::try_from(row.long_attempt_streak)
            .unwrap_or(0)
            .saturating_add(1),
        _ => u32::try_from(row.long_attempt_streak).unwrap_or(0),
    };
    let queue = queue_view(&mut tx, adapters, claim.store_id).await?;
    let next = next_attempt(
        policy,
        &state,
        Finished {
            outcome: finish.outcome,
            hit_long_limit: finish.hit_long_limit,
            long_limit_streak: streak,
            at: clock,
        },
        queue,
    );
    let report = &finish.report;
    let closed = sqlx::query!(
        "UPDATE store_attempts SET finished_at = $2, outcome = $3, offers_read = $4, \
             offers_updated = $5, offers_verified = $6, offers_rejected = $7, offers_suspected = $8, \
             offers_reactivated = $9, offers_not_found = $10, offers_unmatched = $11, \
             error_kind = $12, error_detail = $13, next_attempt_at = $14 \
         WHERE id = $1 AND outcome = 'running'",
        claim.attempt_id,
        at(clock),
        finish.outcome.as_str(),
        count(report.offers_read),
        count(report.offers_updated),
        count(report.offers_verified),
        count(report.offers_rejected),
        count(report.offers_suspected),
        count(report.offers_reactivated),
        count(report.offers_not_found),
        count(report.offers_unmatched),
        report.error_kind.as_deref(),
        report.error_detail.as_deref(),
        at(next),
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if closed != 1 {
        return Err(DbError::Catalog(format!(
            "a tentativa {} não estava em andamento",
            claim.attempt_id
        )));
    }
    write_store_state(&mut tx, claim.store_id, &state).await?;
    let duration = clock.saturating_sub(claim.started_at).max(0);
    sqlx::query!(
        "UPDATE stores SET next_attempt_at = $2, lease_token = NULL, lease_until = NULL, \
             last_attempt_at = $3, last_attempt_outcome = $4, last_attempt_duration_ms = $5, \
             long_attempt_streak = $6 \
         WHERE id = $1",
        claim.store_id,
        at(next),
        at(claim.started_at),
        finish.outcome.as_str(),
        duration / 1_000,
        i32::try_from(streak).unwrap_or(i32::MAX),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(Settled {
        state,
        next_attempt_at: next,
        duration,
    }))
}

/// Liga ou desliga a coleta automática de uma loja. `adapter: None` desliga. Devolve `false` se a loja
/// não existe. A loja entra na fila na hora.
pub async fn assign_adapter(
    pool: &PgPool,
    store_name: &str,
    adapter: Option<&str>,
) -> Result<bool, DbError> {
    let updated = sqlx::query!(
        "UPDATE stores SET adapter = $2, \
             next_attempt_at = CASE WHEN $2::text IS NULL THEN NULL ELSE COALESCE(next_attempt_at, now()) END \
         WHERE name = $1 RETURNING id",
        store_name,
        adapter
    )
    .fetch_optional(pool)
    .await?;
    Ok(updated.is_some())
}

/// Liga o identificador da fonte a uma oferta (SKU, id do anúncio), para o worker reconhecer o item.
pub async fn set_external_id(
    pool: &PgPool,
    offer_id: i64,
    external_id: Option<&str>,
) -> Result<bool, DbError> {
    let updated = sqlx::query!(
        "UPDATE offers SET external_id = $2 WHERE id = $1 RETURNING id",
        offer_id,
        external_id
    )
    .fetch_optional(pool)
    .await?;
    Ok(updated.is_some())
}

/// Situação do worker, gravada a cada mudança e a cada renovação de lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerState {
    Collecting,
    Idle,
    Stopped,
}

impl WorkerState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Collecting => "collecting",
            Self::Idle => "idle",
            Self::Stopped => "stopped",
        }
    }
}

/// O que o worker está fazendo agora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heartbeat<'a> {
    pub worker_id: &'a str,
    pub state: WorkerState,
    pub started_at: i64,
    pub current_store_id: Option<i64>,
    pub current_attempt_id: Option<i64>,
    pub cycle_started_at: Option<i64>,
    pub cycle_finished_at: Option<i64>,
    pub next_wakeup_at: Option<i64>,
}

pub async fn heartbeat(pool: &PgPool, beat: &Heartbeat<'_>) -> Result<(), DbError> {
    let optional = |micros: Option<i64>| micros.and_then(instant);
    sqlx::query!(
        "INSERT INTO worker_status (singleton, worker_id, state, started_at, heartbeat_at, \
                                    current_store_id, current_attempt_id, last_cycle_started_at, \
                                    last_cycle_finished_at, next_wakeup_at) \
         VALUES (TRUE, $1, $2, $3, now(), $4, $5, $6, $7, $8) \
         ON CONFLICT (singleton) DO UPDATE SET worker_id = EXCLUDED.worker_id, state = EXCLUDED.state, \
             started_at = EXCLUDED.started_at, heartbeat_at = now(), \
             current_store_id = EXCLUDED.current_store_id, \
             current_attempt_id = EXCLUDED.current_attempt_id, \
             last_cycle_started_at = COALESCE(EXCLUDED.last_cycle_started_at, \
                                              worker_status.last_cycle_started_at), \
             last_cycle_finished_at = COALESCE(EXCLUDED.last_cycle_finished_at, \
                                               worker_status.last_cycle_finished_at), \
             next_wakeup_at = EXCLUDED.next_wakeup_at",
        beat.worker_id,
        beat.state.as_str(),
        at(beat.started_at),
        beat.current_store_id,
        beat.current_attempt_id,
        optional(beat.cycle_started_at),
        optional(beat.cycle_finished_at),
        optional(beat.next_wakeup_at),
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Próximo vencimento entre as lojas com um dos adaptadores, para o worker dormir até lá.
pub async fn next_due(pool: &PgPool, adapters: &[String]) -> Result<Option<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT min(COALESCE(next_attempt_at, now())) FROM stores WHERE adapter = ANY($1)",
        adapters
    )
    .fetch_one(pool)
    .await?
    .map(micros))
}

/// Uma loja na fila, para o relatório de situação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreQueueRow {
    pub name: String,
    pub adapter: Option<String>,
    pub status: StoreStatus,
    pub consecutive_failures: u32,
    pub next_attempt_at: Option<i64>,
    pub lease_until: Option<i64>,
    pub last_attempt_at: Option<i64>,
    pub last_attempt_outcome: Option<String>,
    pub last_attempt_duration_ms: Option<i64>,
    pub last_offers_verified: Option<i32>,
    pub last_offers_updated: Option<i32>,
    pub last_offers_rejected: Option<i32>,
    pub last_offers_reactivated: Option<i32>,
}

/// A situação do worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerRow {
    pub worker_id: String,
    pub state: String,
    pub heartbeat_at: i64,
    pub current_store: Option<String>,
    pub last_cycle_started_at: Option<i64>,
    pub last_cycle_finished_at: Option<i64>,
    pub next_wakeup_at: Option<i64>,
}

/// Fila e worker num instante só de leitura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueReport {
    pub now: i64,
    pub stores: Vec<StoreQueueRow>,
    pub worker: Option<WorkerRow>,
}

impl QueueReport {
    /// Atraso da loja vencida há mais tempo (`queue_lag`, ARCHITECTURE.md seção 6); zero sem atraso.
    pub fn lag(&self) -> i64 {
        self.stores
            .iter()
            .filter(|store| store.adapter.is_some())
            .filter_map(|store| store.next_attempt_at)
            .map(|due| self.now - due)
            .max()
            .unwrap_or(0)
            .max(0)
    }
}

pub async fn queue_report(pool: &PgPool) -> Result<QueueReport, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let clock = now(&mut tx).await?;
    let rows = sqlx::query!(
        r#"SELECT s.name, s.adapter, s.status, s.consecutive_failures, s.next_attempt_at, s.lease_until,
                  s.last_attempt_at, s.last_attempt_outcome, s.last_attempt_duration_ms,
                  a.offers_verified, a.offers_updated, a.offers_rejected, a.offers_reactivated
           FROM stores s
           LEFT JOIN LATERAL (
               SELECT offers_verified, offers_updated, offers_rejected, offers_reactivated
               FROM store_attempts WHERE store_id = s.id AND outcome <> 'running'
               ORDER BY started_at DESC, id DESC LIMIT 1
           ) a ON TRUE
           ORDER BY s.adapter IS NULL, s.next_attempt_at NULLS LAST, s.name"#
    )
    .fetch_all(&mut *tx)
    .await?;
    let worker = sqlx::query!(
        "SELECT w.worker_id, w.state, w.heartbeat_at, s.name AS \"store?\", w.last_cycle_started_at, \
                w.last_cycle_finished_at, w.next_wakeup_at \
         FROM worker_status w LEFT JOIN stores s ON s.id = w.current_store_id"
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut stores = Vec::with_capacity(rows.len());
    for row in rows {
        stores.push(StoreQueueRow {
            status: StoreStatus::parse(&row.status)
                .ok_or_else(|| DbError::Catalog(format!("situação de loja: {:?}", row.status)))?,
            consecutive_failures: u32::try_from(row.consecutive_failures).unwrap_or(0),
            name: row.name,
            adapter: row.adapter,
            next_attempt_at: row.next_attempt_at.map(micros),
            lease_until: row.lease_until.map(micros),
            last_attempt_at: row.last_attempt_at.map(micros),
            last_attempt_outcome: row.last_attempt_outcome,
            last_attempt_duration_ms: row.last_attempt_duration_ms,
            last_offers_verified: row.offers_verified,
            last_offers_updated: row.offers_updated,
            last_offers_rejected: row.offers_rejected,
            last_offers_reactivated: row.offers_reactivated,
        });
    }
    Ok(QueueReport {
        now: clock,
        stores,
        worker: worker.map(|row| WorkerRow {
            worker_id: row.worker_id,
            state: row.state,
            heartbeat_at: micros(row.heartbeat_at),
            current_store: row.store,
            last_cycle_started_at: row.last_cycle_started_at.map(micros),
            last_cycle_finished_at: row.last_cycle_finished_at.map(micros),
            next_wakeup_at: row.next_wakeup_at.map(micros),
        }),
    })
}

/// Trava global do worker, numa conexão própria fora do pool (RF-75): enquanto ela existir, nenhum outro
/// processo coleta. Se o processo morrer, a conexão fecha e o PostgreSQL libera a trava.
pub struct WorkerLock {
    conn: PgConnection,
    key: i64,
}

/// Tenta a trava sem esperar; `None` se outro worker a tem.
pub async fn try_worker_lock(pool: &PgPool, key: i64) -> Result<Option<WorkerLock>, DbError> {
    let mut conn = pool.acquire().await?.detach();
    let locked = sqlx::query_scalar!(r#"SELECT pg_try_advisory_lock($1) AS "locked!""#, key)
        .fetch_one(&mut conn)
        .await?;
    Ok(locked.then_some(WorkerLock { conn, key }))
}

impl WorkerLock {
    /// Libera a trava e fecha a conexão.
    pub async fn release(mut self) {
        let _ = sqlx::query_scalar!(r#"SELECT pg_advisory_unlock($1) AS "released!""#, self.key)
            .fetch_one(&mut self.conn)
            .await;
    }
}
