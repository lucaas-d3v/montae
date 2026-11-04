//! Adaptador de teste com roteiro e fixtures controladas. Ele só existe nos testes: valida o worker e
//! nunca apresenta dado fictício como coleta real.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::domain::enums::OfferOrigin;
use montae_core::lifecycle::collect::RawPrice;
use montae_core::lifecycle::schedule::SchedulePolicy;
use montae_core::py::datetime::now_utc_micros;
use montae_db::PgPool;
use montae_db::import::import_catalog;
use montae_db::queue::assign_adapter;
use montae_worker::adapter::{
    BoxFuture, FetchBatch, FetchRequest, ItemResult, Registry, SourceAdapter, SourceError,
    SourceErrorKind, SourceItem,
};
use montae_worker::worker::{Worker, WorkerConfig};
use tokio::sync::{Notify, watch};

pub type Reply = Box<dyn Fn(&FetchRequest) -> Result<FetchBatch, SourceError> + Send + Sync>;

/// O que a próxima busca faz.
pub enum Step {
    Reply(Reply),
    /// Espera para sempre, cedendo o controle: cancelável.
    Hang,
    /// Prende a thread: não cancelável no meio. Termina sozinha depois do prazo.
    Block(Duration),
    /// Espera o sinal do teste e então responde.
    Gate(Arc<Notify>, Reply),
    /// Avisa que a busca começou, espera a liberação do teste e então responde.
    Pause {
        started: Arc<Notify>,
        resume: Arc<Notify>,
        reply: Reply,
    },
}

/// Marca, ao ser descartado, que a busca foi cancelada.
struct DropFlag(Arc<AtomicBool>);

impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

pub struct Fixture {
    key: &'static str,
    origin: OfferOrigin,
    steps: Mutex<VecDeque<Step>>,
    pub calls: AtomicUsize,
    pub cancelled: Arc<AtomicBool>,
    /// (início, fim) de cada busca, para provar que nunca há duas ao mesmo tempo.
    pub spans: Arc<Mutex<Vec<(Instant, Instant)>>>,
}

impl Fixture {
    pub fn new(key: &'static str, steps: Vec<Step>) -> Arc<Self> {
        Arc::new(Self {
            key,
            origin: OfferOrigin::Feed,
            steps: Mutex::new(steps.into()),
            calls: AtomicUsize::new(0),
            cancelled: Arc::new(AtomicBool::new(false)),
            spans: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub fn push(&self, step: Step) {
        self.steps.lock().unwrap().push_back(step);
    }
}

impl SourceAdapter for Fixture {
    fn key(&self) -> &str {
        self.key
    }

    fn origin(&self) -> OfferOrigin {
        self.origin
    }

    fn fetch<'a>(
        &'a self,
        request: &'a FetchRequest,
    ) -> BoxFuture<'a, Result<FetchBatch, SourceError>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let step = self.steps.lock().unwrap().pop_front();
        let cancelled = Arc::clone(&self.cancelled);
        let spans = Arc::clone(&self.spans);
        Box::pin(async move {
            let started = Instant::now();
            let result = match step {
                None => Err(SourceError {
                    kind: SourceErrorKind::Temporary,
                    detail: "roteiro de teste esgotado".to_owned(),
                }),
                Some(Step::Reply(reply)) => {
                    // Uma busca de verdade leva algum tempo; isso deixa a sobreposição visível.
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    reply(request)
                }
                Some(Step::Hang) => {
                    let _flag = DropFlag(cancelled);
                    std::future::pending::<()>().await;
                    unreachable!()
                }
                Some(Step::Block(duration)) => {
                    std::thread::sleep(duration);
                    Err(SourceError {
                        kind: SourceErrorKind::Temporary,
                        detail: "bloqueou".to_owned(),
                    })
                }
                Some(Step::Gate(gate, reply)) => {
                    gate.notified().await;
                    reply(request)
                }
                Some(Step::Pause {
                    started,
                    resume,
                    reply,
                }) => {
                    started.notify_one();
                    resume.notified().await;
                    reply(request)
                }
            };
            spans.lock().unwrap().push((started, Instant::now()));
            result
        })
    }
}

/// Preço e estoque atuais das ofertas de uma loja, por URL.
pub async fn current_offers(pool: &PgPool, store: &str) -> HashMap<String, (i64, Option<bool>)> {
    sqlx::query_as::<_, (String, i64, Option<bool>)>(
        "SELECT o.url, o.price_cents, o.in_stock FROM offers o JOIN stores s ON s.id = o.store_id \
         WHERE s.name = $1 AND o.removed_at IS NULL",
    )
    .bind(store)
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|(url, price, stock)| (url, (price, stock)))
    .collect()
}

/// Item encontrado, lido agora.
pub fn found(url: &str, price: i64, currency: Option<&str>, in_stock: Option<bool>) -> SourceItem {
    SourceItem {
        external_id: None,
        url: Some(url.to_owned()),
        result: ItemResult::Found(RawPrice {
            price_cents: Some(price),
            currency: currency.map(str::to_owned),
            in_stock,
            observed_at: Some(now_utc_micros() - 1_000),
        }),
    }
}

/// Resposta com todas as ofertas pedidas, ao preço e estoque dados por `prices` (por URL).
pub fn echo(prices: HashMap<String, (i64, Option<bool>)>) -> Reply {
    Box::new(move |request: &FetchRequest| {
        Ok(FetchBatch {
            items: request
                .offers
                .iter()
                .filter_map(|offer| {
                    let url = offer.url.as_deref()?;
                    let (price, stock) = prices.get(url)?;
                    Some(found(url, *price, Some("BRL"), *stock))
                })
                .collect(),
        })
    })
}

/// Resposta com só as `count` primeiras ofertas pedidas.
pub fn echo_first(prices: HashMap<String, (i64, Option<bool>)>, count: usize) -> Reply {
    Box::new(move |request: &FetchRequest| {
        Ok(FetchBatch {
            items: request
                .offers
                .iter()
                .take(count)
                .filter_map(|offer| {
                    let url = offer.url.as_deref()?;
                    let (price, stock) = prices.get(url)?;
                    Some(found(url, *price, Some("BRL"), *stock))
                })
                .collect(),
        })
    })
}

pub fn fails(kind: SourceErrorKind) -> Reply {
    Box::new(move |_: &FetchRequest| {
        Err(SourceError {
            kind,
            detail: "falha simulada".to_owned(),
        })
    })
}

pub fn batch(items: Vec<SourceItem>) -> Reply {
    Box::new(move |_: &FetchRequest| {
        Ok(FetchBatch {
            items: items.clone(),
        })
    })
}

/// Importa o catálogo real e liga a coleta automática das lojas dadas, com os adaptadores dados.
pub async fn setup(pool: &PgPool, stores: &[(&str, &str)]) {
    let catalog = load_catalog_or_unavailable(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/catalog.json"),
    )
    .unwrap();
    import_catalog(pool, &catalog).await.unwrap();
    for (store, adapter) in stores {
        assert!(assign_adapter(pool, store, Some(adapter)).await.unwrap());
    }
}

pub fn registry(adapters: &[Arc<Fixture>]) -> Registry {
    let mut registry = Registry::default();
    for adapter in adapters {
        registry
            .register(Arc::clone(adapter) as Arc<dyn SourceAdapter>)
            .unwrap();
    }
    registry
}

pub fn config(schedule: SchedulePolicy) -> WorkerConfig {
    let mut config = WorkerConfig::new("teste");
    config.schedule = schedule;
    config.lease = Duration::from_secs(30);
    config.lease_renew_every = Duration::from_secs(10);
    config.idle_sleep_max = Duration::from_secs(1);
    config
}

pub fn worker(pool: &PgPool, adapters: &[Arc<Fixture>]) -> (Worker, watch::Sender<bool>) {
    worker_with(pool, adapters, config(SchedulePolicy::SPECIFIED))
}

pub fn worker_with(
    pool: &PgPool,
    adapters: &[Arc<Fixture>],
    config: WorkerConfig,
) -> (Worker, watch::Sender<bool>) {
    let (stop, shutdown) = watch::channel(false);
    (
        Worker::new(pool.clone(), registry(adapters), config, shutdown),
        stop,
    )
}

/// Situação gravada da loja.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct StoreRow {
    pub status: String,
    pub consecutive_failures: i32,
    pub lease_token: Option<String>,
    pub last_attempt_outcome: Option<String>,
    pub long_attempt_streak: i32,
}

pub async fn store_row(pool: &PgPool, store: &str) -> StoreRow {
    sqlx::query_as(
        "SELECT status, consecutive_failures, lease_token::text AS lease_token, last_attempt_outcome, \
                long_attempt_streak \
         FROM stores WHERE name = $1",
    )
    .bind(store)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Atraso da próxima tentativa em relação ao fim da última, em segundos.
pub async fn retry_delay(pool: &PgPool, store: &str) -> i64 {
    let seconds: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM s.next_attempt_at - a.finished_at)::float8 \
         FROM stores s JOIN store_attempts a ON a.store_id = s.id \
         WHERE s.name = $1 ORDER BY a.id DESC LIMIT 1",
    )
    .bind(store)
    .fetch_one(pool)
    .await
    .unwrap();
    seconds.round() as i64
}

/// Torna a loja vencida de novo, como se o tempo tivesse passado.
pub async fn make_due(pool: &PgPool, store: &str) {
    sqlx::query("UPDATE stores SET next_attempt_at = now() - interval '1 second' WHERE name = $1")
        .bind(store)
        .execute(pool)
        .await
        .unwrap();
}

pub async fn published_offers(pool: &PgPool, store: &str) -> usize {
    montae_db::published::load_published(pool)
        .await
        .unwrap()
        .catalog
        .prices
        .iter()
        .filter(|price| price.store == store)
        .count()
}
