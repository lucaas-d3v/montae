//! O ciclo de coleta (M4; RF-74 a RF-83, PT-01 a PT-03, CA-02, CA-03, CA-08).
//!
//! Um ciclo pega a trava global do worker no PostgreSQL (um segundo processo sai sem agir, RF-75), recupera
//! tentativas abandonadas e processa as lojas vencidas **uma por vez**, até não sobrar nenhuma:
//!
//! 1. reivindica a loja (lease) e abre a tentativa;
//! 2. pede à fonte todas as ofertas da loja, numa tarefa própria, com o limite da tentativa (RF-76, RF-77);
//!    no limite, a busca é abortada e a loja vai para o fim da fila;
//! 3. valida cada item (origem, identidade, preço, moeda) e grava cada observação numa transação própria:
//!    a mudança aparece na API sem esperar as outras lojas (RF-89);
//! 4. encerra a tentativa: situação da loja, próxima tentativa e liberação do lease, numa transação.
//!
//! Banco fora do ar interrompe o ciclo: o que foi gravado está completo, oferta a oferta, e a tentativa
//! aberta é recuperada como `interrupted` quando o lease vencer.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use montae_core::domain::price::format_utc_micros;
use montae_core::lifecycle::collect::{Rejection, validate};
use montae_core::lifecycle::offer::{ObservationKind, SuspectPolicy};
use montae_core::lifecycle::schedule::SchedulePolicy;
use montae_core::lifecycle::store::{AttemptOutcome, StoreState, StoreStatus};
use montae_db::lifecycle::{AttemptReport, Recording, record_observation_with};
use montae_db::queue::{
    Claim, Finish, Heartbeat, Issue, IssueKind, QueueOffer, WorkerState, claim_next, finish,
    heartbeat, next_due, record_issues, recover_abandoned, renew_lease, store_offers,
    try_worker_lock,
};
use montae_db::{DbError, PgPool};
use tokio::sync::watch;

use crate::adapter::{FetchBatch, FetchRequest, ItemResult, Registry, RequestedOffer, SourceItem};

/// Chave da trava global do worker no PostgreSQL (`pg_try_advisory_lock`).
pub const WORKER_LOCK_KEY: i64 = 0x4d4f_4e54_4145_5752; // "MONTAEWR"

/// Ajustes do worker. Os prazos de produto vêm de `SchedulePolicy::SPECIFIED`; o limiar de preço suspeito,
/// de `SuspectPolicy::PROVISIONAL` (C-05, provisório).
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub worker_id: String,
    pub schedule: SchedulePolicy,
    pub suspect: SuspectPolicy,
    /// Duração do lease de uma loja; ele é renovado a cada `lease_renew_every` enquanto a coleta anda.
    pub lease: Duration,
    pub lease_renew_every: Duration,
    /// No modo contínuo, espera máxima entre ciclos, mesmo sem loja vencendo.
    pub idle_sleep_max: Duration,
}

impl WorkerConfig {
    pub fn new(worker_id: impl Into<String>) -> Self {
        Self {
            worker_id: worker_id.into(),
            schedule: SchedulePolicy::SPECIFIED,
            suspect: SuspectPolicy::PROVISIONAL,
            lease: Duration::from_secs(5 * 60),
            lease_renew_every: Duration::from_secs(60),
            idle_sleep_max: Duration::from_secs(5 * 60),
        }
    }
}

/// Falha que encerra o ciclo.
#[derive(Debug)]
pub enum WorkerError {
    Database(DbError),
}

impl std::fmt::Display for WorkerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "banco indisponível para o worker: {error}"),
        }
    }
}

impl std::error::Error for WorkerError {}

impl From<DbError> for WorkerError {
    fn from(error: DbError) -> Self {
        Self::Database(error)
    }
}

/// O que aconteceu com uma loja no ciclo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptSummary {
    pub store: String,
    pub attempt_id: i64,
    pub outcome: AttemptOutcome,
    pub report: AttemptReport,
    /// Situação da loja depois da tentativa; `None` se o lease foi perdido.
    pub state: Option<StoreState>,
    pub next_attempt_at: Option<i64>,
}

/// Resultado de um ciclo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CycleOutcome {
    /// Outro worker está com a trava: este saiu sem agir (RF-75).
    Busy,
    /// Ciclo completo: as lojas processadas e as tentativas abandonadas recuperadas.
    Done {
        attempts: Vec<AttemptSummary>,
        recovered: u64,
    },
    /// Pedido de parada recebido; a tentativa em andamento foi encerrada como `interrupted`.
    Stopped { attempts: Vec<AttemptSummary> },
}

/// O worker de coleta.
pub struct Worker {
    pool: PgPool,
    registry: Arc<Registry>,
    config: WorkerConfig,
    started_at: i64,
    shutdown: watch::Receiver<bool>,
}

fn now_micros() -> i64 {
    montae_core::py::datetime::now_utc_micros()
}

/// O detalhe de uma falha vai para o banco e para o log: limitado e sem quebras de linha.
fn clip(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    flat.chars().take(500).collect()
}

/// Como o item da fonte se liga a uma oferta da loja: primeiro pelo id na fonte, depois pela URL.
enum Matched<'a> {
    Offer(&'a QueueOffer),
    None,
    Ambiguous,
}

struct OfferIndex<'a> {
    by_external: HashMap<&'a str, Vec<&'a QueueOffer>>,
    by_url: HashMap<&'a str, Vec<&'a QueueOffer>>,
}

impl<'a> OfferIndex<'a> {
    fn new(offers: &'a [QueueOffer]) -> Self {
        let mut by_external: HashMap<&str, Vec<&QueueOffer>> = HashMap::new();
        let mut by_url: HashMap<&str, Vec<&QueueOffer>> = HashMap::new();
        for offer in offers {
            if let Some(id) = offer.external_id.as_deref() {
                by_external.entry(id).or_default().push(offer);
            }
            if let Some(url) = offer.url.as_deref() {
                by_url.entry(url).or_default().push(offer);
            }
        }
        Self {
            by_external,
            by_url,
        }
    }

    fn find(&self, item: &SourceItem) -> Matched<'a> {
        let candidates = item
            .external_id
            .as_deref()
            .and_then(|id| self.by_external.get(id))
            .or_else(|| item.url.as_deref().and_then(|url| self.by_url.get(url)));
        match candidates.map(Vec::as_slice) {
            Some([offer]) => Matched::Offer(offer),
            Some([]) | None => Matched::None,
            Some(_) => Matched::Ambiguous,
        }
    }
}

impl Worker {
    pub fn new(
        pool: PgPool,
        registry: Registry,
        config: WorkerConfig,
        shutdown: watch::Receiver<bool>,
    ) -> Self {
        Self {
            pool,
            registry: Arc::new(registry),
            config,
            started_at: now_micros(),
            shutdown,
        }
    }

    fn adapters(&self) -> Vec<String> {
        self.registry.keys()
    }

    fn stopping(&self) -> bool {
        *self.shutdown.borrow()
    }

    async fn beat(
        &self,
        state: WorkerState,
        claim: Option<&Claim>,
        cycle: (Option<i64>, Option<i64>),
        next: Option<i64>,
    ) {
        let result = heartbeat(
            &self.pool,
            &Heartbeat {
                worker_id: &self.config.worker_id,
                state,
                started_at: self.started_at,
                current_store_id: claim.map(|claim| claim.store_id),
                current_attempt_id: claim.map(|claim| claim.attempt_id),
                cycle_started_at: cycle.0,
                cycle_finished_at: cycle.1,
                next_wakeup_at: next,
            },
        )
        .await;
        // A situação é informativa: falhar ao gravá-la não muda a coleta, que tem suas próprias garantias.
        if let Err(error) = result {
            tracing::warn!(error = %error, "não foi possível gravar a situação do worker");
        }
    }

    /// Um ciclo completo: processa as lojas vencidas, uma por vez, até não sobrar nenhuma.
    pub async fn run_cycle(&self) -> Result<CycleOutcome, WorkerError> {
        let Some(lock) = try_worker_lock(&self.pool, WORKER_LOCK_KEY).await? else {
            tracing::info!("outro worker está coletando; este sai sem agir (RF-75)");
            return Ok(CycleOutcome::Busy);
        };
        let result = self.cycle_locked().await;
        lock.release().await;
        result
    }

    async fn cycle_locked(&self) -> Result<CycleOutcome, WorkerError> {
        let cycle_started = now_micros();
        let adapters = self.adapters();
        self.beat(
            WorkerState::Collecting,
            None,
            (Some(cycle_started), None),
            None,
        )
        .await;
        let recovered = recover_abandoned(&self.pool).await?;
        if recovered > 0 {
            tracing::warn!(
                recovered,
                "tentativas abandonadas recuperadas como interrompidas"
            );
        }
        let mut attempts = Vec::new();
        if adapters.is_empty() {
            tracing::info!("nenhum adaptador autorizado neste binário: nada a coletar");
        }
        while !adapters.is_empty() && !self.stopping() {
            let Some(claim) = claim_next(
                &self.pool,
                &adapters,
                &self.config.worker_id,
                self.config.lease,
                &self.config.schedule,
            )
            .await?
            else {
                break;
            };
            let summary = self.process(&claim, &adapters).await?;
            let interrupted = summary.outcome == AttemptOutcome::Interrupted;
            attempts.push(summary);
            if interrupted {
                // Parada pedida ou banco instável: não insiste no mesmo ciclo.
                break;
            }
        }
        let next = next_due(&self.pool, &adapters).await?;
        self.beat(
            WorkerState::Idle,
            None,
            (Some(cycle_started), Some(now_micros())),
            next,
        )
        .await;
        if self.stopping() {
            return Ok(CycleOutcome::Stopped { attempts });
        }
        Ok(CycleOutcome::Done {
            attempts,
            recovered,
        })
    }

    #[allow(clippy::too_many_lines)]
    async fn process(
        &self,
        claim: &Claim,
        adapters: &[String],
    ) -> Result<AttemptSummary, WorkerError> {
        self.beat(WorkerState::Collecting, Some(claim), (None, None), None)
            .await;
        let started = Instant::now();
        let limit = Duration::from_micros(u64::try_from(claim.attempt_limit).unwrap_or(0));
        let deadline = started + limit;
        let long = claim.is_long(&self.config.schedule);
        tracing::info!(
            store = %claim.store_name,
            attempt = claim.attempt_id,
            adapter = %claim.adapter,
            limit_seconds = limit.as_secs(),
            long_limit = long,
            failures = claim.state.consecutive_failures,
            "coleta iniciada"
        );

        // O lease é renovado enquanto a loja estiver em processamento; perdê-lo para a gravação. A mesma
        // renovação mantém o sinal de vida do worker, para uma tentativa longa (até 2 h) não parecer parada.
        let lease_lost = Arc::new(AtomicBool::new(false));
        let renewer = {
            let pool = self.pool.clone();
            let claim = claim.clone();
            let lost = Arc::clone(&lease_lost);
            let lease = self.config.lease;
            let every = self.config.lease_renew_every;
            let worker_id = self.config.worker_id.clone();
            let started_at = self.started_at;
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(every).await;
                    match renew_lease(&pool, &claim, lease).await {
                        Ok(true) => {
                            let beat = Heartbeat {
                                worker_id: &worker_id,
                                state: WorkerState::Collecting,
                                started_at,
                                current_store_id: Some(claim.store_id),
                                current_attempt_id: Some(claim.attempt_id),
                                cycle_started_at: None,
                                cycle_finished_at: None,
                                next_wakeup_at: None,
                            };
                            if let Err(error) = heartbeat(&pool, &beat).await {
                                tracing::warn!(error = %error, "sinal de vida não gravado");
                            }
                        }
                        Ok(false) => {
                            lost.store(true, Ordering::SeqCst);
                            break;
                        }
                        Err(error) => {
                            tracing::warn!(error = %error, "lease não renovado; tenta de novo");
                        }
                    }
                }
            })
        };

        let mut report = AttemptReport::default();
        let (outcome, hit_long) = match store_offers(&self.pool, claim.store_id).await {
            Err(error) => {
                renewer.abort();
                return Err(error.into());
            }
            Ok(offers) => {
                let fetched = self.fetch(claim, &offers, limit).await;
                match fetched {
                    Fetched::Stopped => {
                        report.error_kind = Some("shutdown".to_owned());
                        report.error_detail = Some("o worker recebeu pedido de parada".to_owned());
                        (AttemptOutcome::Interrupted, false)
                    }
                    Fetched::TimedOut => {
                        report.error_kind = Some("timeout".to_owned());
                        report.error_detail = Some(format!(
                            "a busca passou de {} s e foi abortada",
                            limit.as_secs()
                        ));
                        (AttemptOutcome::Timeout, long)
                    }
                    Fetched::Panicked => {
                        report.error_kind = Some("adapter_panic".to_owned());
                        report.error_detail =
                            Some("o adaptador encerrou com erro interno".to_owned());
                        (AttemptOutcome::Failure, false)
                    }
                    Fetched::Error(error) => {
                        report.error_kind = Some(error.kind.as_str().to_owned());
                        report.error_detail = Some(clip(&error.detail));
                        (AttemptOutcome::Failure, false)
                    }
                    Fetched::Batch(batch) if batch.items.is_empty() && !offers.is_empty() => {
                        // Lote vazio não prova que tudo esgotou: é falha da fonte, e nada muda nas ofertas.
                        report.error_kind = Some("invalid_response".to_owned());
                        report.error_detail = Some(format!(
                            "a fonte não trouxe nenhum item para {} ofertas",
                            offers.len()
                        ));
                        (AttemptOutcome::Failure, false)
                    }
                    Fetched::Batch(batch) => {
                        match self
                            .apply(claim, &offers, batch, deadline, &lease_lost, &mut report)
                            .await
                        {
                            Ok(Applied::Complete) => (AttemptOutcome::Success, false),
                            Ok(Applied::OutOfTime) => {
                                report.error_kind = Some("timeout".to_owned());
                                report.error_detail = Some(
                                    "o limite da tentativa acabou durante a gravação".to_owned(),
                                );
                                (AttemptOutcome::Timeout, long)
                            }
                            Ok(Applied::LeaseLost) => {
                                report.error_kind = Some("lease_lost".to_owned());
                                (AttemptOutcome::Interrupted, false)
                            }
                            Err(error) => {
                                // Banco instável no meio da gravação: o que foi gravado está completo, oferta
                                // a oferta; a tentativa não é culpa da loja.
                                renewer.abort();
                                tracing::error!(
                                    store = %claim.store_name,
                                    attempt = claim.attempt_id,
                                    error = %error,
                                    "gravação interrompida por falha do banco"
                                );
                                report.error_kind = Some("database".to_owned());
                                report.error_detail = Some(clip(&error.to_string()));
                                let summary = self
                                    .close(
                                        claim,
                                        adapters,
                                        AttemptOutcome::Interrupted,
                                        report,
                                        false,
                                    )
                                    .await;
                                return match summary {
                                    Ok(summary) => Ok(summary),
                                    Err(_) => Err(error.into()),
                                };
                            }
                        }
                    }
                }
            }
        };
        renewer.abort();
        let summary = self
            .close(claim, adapters, outcome, report, hit_long)
            .await?;
        tracing::info!(
            store = %summary.store,
            attempt = summary.attempt_id,
            outcome = summary.outcome.as_str(),
            duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            read = summary.report.offers_read,
            verified = summary.report.offers_verified,
            updated = summary.report.offers_updated,
            rejected = summary.report.offers_rejected,
            suspected = summary.report.offers_suspected,
            reactivated = summary.report.offers_reactivated,
            not_found = summary.report.offers_not_found,
            unmatched = summary.report.offers_unmatched,
            error = summary.report.error_kind.as_deref().unwrap_or(""),
            store_status = summary.state.map_or("lease_lost", |state| state.status.as_str()),
            next_attempt = %summary.next_attempt_at.map(format_utc_micros).unwrap_or_default(),
            "coleta encerrada"
        );
        Ok(summary)
    }

    async fn close(
        &self,
        claim: &Claim,
        adapters: &[String],
        outcome: AttemptOutcome,
        report: AttemptReport,
        hit_long_limit: bool,
    ) -> Result<AttemptSummary, WorkerError> {
        let settled = finish(
            &self.pool,
            claim,
            &Finish {
                outcome,
                report: report.clone(),
                hit_long_limit,
            },
            adapters,
            &self.config.schedule,
        )
        .await?;
        if settled.is_none() {
            tracing::warn!(
                store = %claim.store_name,
                attempt = claim.attempt_id,
                "o lease foi perdido: outro worker assumiu a loja, e esta tentativa não grava o resultado"
            );
        }
        if let Some(settled) = settled
            && settled.state.status == StoreStatus::Suspended
            && claim.state.status != StoreStatus::Suspended
        {
            tracing::warn!(
                store = %claim.store_name,
                failures = settled.state.consecutive_failures,
                "loja suspensa: as ofertas dela saíram das recomendações (RF-37, RF-81)"
            );
        }
        Ok(AttemptSummary {
            store: claim.store_name.clone(),
            attempt_id: claim.attempt_id,
            outcome,
            report,
            state: settled.map(|settled| settled.state),
            next_attempt_at: settled.map(|settled| settled.next_attempt_at),
        })
    }

    /// Busca na fonte numa tarefa própria, abortada no limite ou no pedido de parada.
    async fn fetch(&self, claim: &Claim, offers: &[QueueOffer], limit: Duration) -> Fetched {
        let Some(adapter) = self.registry.get(&claim.adapter) else {
            return Fetched::Error(crate::adapter::SourceError {
                kind: crate::adapter::SourceErrorKind::Permanent,
                detail: format!("adaptador {} ausente neste binário", claim.adapter),
            });
        };
        let request = FetchRequest {
            store_id: claim.store_id,
            store_name: claim.store_name.clone(),
            offers: offers
                .iter()
                .map(|offer| RequestedOffer {
                    offer_id: offer.offer_id,
                    external_id: offer.external_id.clone(),
                    url: offer.url.clone(),
                    currency: offer.currency,
                })
                .collect(),
        };
        // A busca roda numa thread própria, com runtime próprio: nem um adaptador que prenda a thread segura
        // o worker. No limite, o worker pede o cancelamento, e o futuro da busca é descartado.
        let (result_tx, result_rx) = tokio::sync::oneshot::channel();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
        let spawned = std::thread::Builder::new()
            .name(format!("montae-fetch-{}", claim.store_id))
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                runtime.block_on(async move {
                    tokio::select! {
                        result = adapter.fetch(&request) => {
                            let _ = result_tx.send(result);
                        }
                        _ = cancel_rx => {}
                    }
                });
            });
        if spawned.is_err() {
            return Fetched::Panicked;
        }
        let mut shutdown = self.shutdown.clone();
        let stop = async move {
            loop {
                if *shutdown.borrow_and_update() {
                    return;
                }
                if shutdown.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        };
        tokio::select! {
            received = tokio::time::timeout(limit, result_rx) => match received {
                Ok(Ok(Ok(batch))) => Fetched::Batch(batch),
                Ok(Ok(Err(error))) => Fetched::Error(error),
                // A thread terminou sem resposta: o adaptador entrou em pânico.
                Ok(Err(_)) => Fetched::Panicked,
                Err(_) => {
                    let _ = cancel_tx.send(());
                    Fetched::TimedOut
                }
            },
            () = stop => {
                let _ = cancel_tx.send(());
                Fetched::Stopped
            }
        }
    }

    /// Valida e grava cada item; cada oferta é uma transação.
    async fn apply(
        &self,
        claim: &Claim,
        offers: &[QueueOffer],
        batch: FetchBatch,
        deadline: Instant,
        lease_lost: &AtomicBool,
        report: &mut AttemptReport,
    ) -> Result<Applied, DbError> {
        let adapter_origin = self
            .registry
            .get(&claim.adapter)
            .map(|adapter| adapter.origin())
            .expect("o adaptador existia na busca");
        // Ofertas que aguardavam validação: verificadas antes da suspensão da loja (RF-39).
        let cutoff = match claim.state.status {
            StoreStatus::Suspended => claim.state.suspended_at,
            StoreStatus::Recovering => claim.state.revalidation_cutoff,
            StoreStatus::Active | StoreStatus::Degraded => None,
        };
        let recording = Recording {
            attempt_id: Some(claim.attempt_id),
            origin: Some(adapter_origin),
            policy: self.config.suspect,
        };
        let index = OfferIndex::new(offers);
        let mut seen: HashSet<i64> = HashSet::new();
        let mut issues: Vec<Issue> = Vec::new();
        let mut status = Applied::Complete;
        for item in batch.items {
            if Instant::now() >= deadline {
                status = Applied::OutOfTime;
                break;
            }
            if lease_lost.load(Ordering::SeqCst) {
                status = Applied::LeaseLost;
                break;
            }
            report.offers_read += 1;
            let reference = item.external_id.clone().or_else(|| item.url.clone());
            let offer = match index.find(&item) {
                Matched::Offer(offer) => offer,
                Matched::None | Matched::Ambiguous => {
                    let ambiguous = matches!(index.find(&item), Matched::Ambiguous);
                    report.offers_unmatched += 1;
                    issues.push(Issue {
                        offer_id: None,
                        external_ref: reference,
                        kind: IssueKind::Unmatched,
                        reason: if ambiguous {
                            "ambiguous_match"
                        } else {
                            "no_matching_offer"
                        }
                        .to_owned(),
                        detail: None,
                        price_cents: None,
                        currency: None,
                        observed_at: None,
                    });
                    continue;
                }
            };
            seen.insert(offer.offer_id);
            let raw = match item.result {
                ItemResult::NotFound => {
                    report.offers_not_found += 1;
                    issues.push(Issue {
                        offer_id: Some(offer.offer_id),
                        external_ref: reference,
                        kind: IssueKind::NotFound,
                        reason: "source_not_found".to_owned(),
                        detail: None,
                        price_cents: None,
                        currency: None,
                        observed_at: None,
                    });
                    continue;
                }
                ItemResult::Invalid(detail) => {
                    report.offers_rejected += 1;
                    issues.push(Issue {
                        offer_id: Some(offer.offer_id),
                        external_ref: reference,
                        kind: IssueKind::Rejected,
                        reason: "invalid_item".to_owned(),
                        detail: Some(clip(&detail)),
                        price_cents: None,
                        currency: None,
                        observed_at: None,
                    });
                    continue;
                }
                ItemResult::Found(raw) => raw,
            };
            let rejected = |reason: Rejection, issues: &mut Vec<Issue>| {
                issues.push(Issue {
                    offer_id: Some(offer.offer_id),
                    external_ref: reference.clone(),
                    kind: IssueKind::Rejected,
                    reason: reason.code().to_owned(),
                    detail: None,
                    price_cents: raw.price_cents,
                    currency: raw.currency.clone(),
                    observed_at: raw.observed_at,
                });
            };
            let observation = match validate(adapter_origin, &raw, offer.currency) {
                Ok(observation) => observation,
                Err(reason) => {
                    report.offers_rejected += 1;
                    rejected(reason, &mut issues);
                    continue;
                }
            };
            match record_observation_with(&self.pool, offer.offer_id, &observation, &recording)
                .await
            {
                Ok(recorded) => {
                    let accepted = matches!(
                        recorded.kind,
                        ObservationKind::Unchanged
                            | ObservationKind::Changed
                            | ObservationKind::Resolved
                    );
                    if accepted {
                        report.offers_verified += 1;
                    }
                    match recorded.kind {
                        ObservationKind::Changed => report.offers_updated += 1,
                        ObservationKind::Resolved => {
                            report.offers_updated += 1;
                            report.offers_reactivated += 1;
                        }
                        ObservationKind::Suspected => report.offers_suspected += 1,
                        ObservationKind::Older => {
                            report.offers_rejected += 1;
                            issues.push(Issue {
                                offer_id: Some(offer.offer_id),
                                external_ref: reference.clone(),
                                kind: IssueKind::Rejected,
                                reason: "older_than_recorded".to_owned(),
                                detail: None,
                                price_cents: raw.price_cents,
                                currency: raw.currency.clone(),
                                observed_at: raw.observed_at,
                            });
                        }
                        ObservationKind::New
                        | ObservationKind::Unchanged
                        | ObservationKind::Repeated => {}
                    }
                    // Oferta que aguardava validação e foi confirmada volta individualmente (RF-39, RF-40).
                    if accepted
                        && recorded.kind != ObservationKind::Resolved
                        && cutoff.is_some_and(|cutoff| recorded.previous_verified_at <= cutoff)
                    {
                        report.offers_reactivated += 1;
                    }
                }
                Err(DbError::Observation { error, .. }) => {
                    report.offers_rejected += 1;
                    rejected(Rejection::from_observation(error), &mut issues);
                }
                Err(error) => {
                    // Grava o que já se sabe antes de desistir; se o banco não aceitar, desiste igual.
                    let _ = record_issues(&self.pool, claim, &issues).await;
                    return Err(error);
                }
            }
        }
        if status == Applied::Complete {
            for offer in offers
                .iter()
                .filter(|offer| !seen.contains(&offer.offer_id))
            {
                report.offers_not_found += 1;
                issues.push(Issue {
                    offer_id: Some(offer.offer_id),
                    external_ref: offer.external_id.clone().or_else(|| offer.url.clone()),
                    kind: IssueKind::NotFound,
                    reason: "absent_from_batch".to_owned(),
                    detail: None,
                    price_cents: None,
                    currency: None,
                    observed_at: None,
                });
            }
        }
        record_issues(&self.pool, claim, &issues).await?;
        Ok(status)
    }

    /// Modo contínuo: ciclos até o pedido de parada, dormindo até a próxima loja vencer.
    pub async fn serve(&self) -> Result<(), WorkerError> {
        let mut shutdown = self.shutdown.clone();
        loop {
            let wait = match self.run_cycle().await {
                Ok(CycleOutcome::Stopped { .. }) => break,
                Ok(CycleOutcome::Busy) => self.config.idle_sleep_max,
                Ok(CycleOutcome::Done { .. }) => {
                    let next = next_due(&self.pool, &self.adapters()).await.ok().flatten();
                    let until = next.map_or(self.config.idle_sleep_max, |due| {
                        Duration::from_micros(u64::try_from(due - now_micros()).unwrap_or(0))
                    });
                    until.clamp(Duration::from_secs(1), self.config.idle_sleep_max)
                }
                Err(error) => {
                    tracing::error!(error = %error, "ciclo interrompido; tenta de novo em 1 min");
                    Duration::from_secs(60).min(self.config.idle_sleep_max)
                }
            };
            if self.stopping() {
                break;
            }
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                _ = shutdown.changed() => {}
            }
            if self.stopping() {
                break;
            }
        }
        self.beat(WorkerState::Stopped, None, (None, None), None)
            .await;
        Ok(())
    }
}

enum Fetched {
    Batch(FetchBatch),
    Error(crate::adapter::SourceError),
    TimedOut,
    Panicked,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Applied {
    Complete,
    OutOfTime,
    LeaseLost,
}
