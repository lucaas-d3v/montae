//! O worker de coleta contra o PostgreSQL real (M4). Cada teste recebe um banco novo, migrado, com o
//! catálogo real importado. As fontes são adaptadores de teste com roteiro: validam o worker e nunca viram
//! coleta real.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{
    Fixture, Step, batch, config, current_offers, echo, echo_first, fails, found, make_due,
    published_offers, retry_delay, setup, store_row, worker, worker_with,
};
use montae_core::lifecycle::MICROS_PER_HOUR;
use montae_core::lifecycle::schedule::SchedulePolicy;
use montae_core::lifecycle::store::AttemptOutcome;
use montae_db::queue::{claim_next, recover_abandoned, try_worker_lock};
use montae_worker::adapter::{ItemResult, SourceErrorKind, SourceItem};
use montae_worker::worker::{CycleOutcome, WORKER_LOCK_KEY};
use sqlx::PgPool;
use tokio::sync::Notify;

const KABUM: &str = "KaBuM!";
const AMAZON: &str = "Amazon Brasil";

fn attempts(outcome: CycleOutcome) -> Vec<montae_worker::worker::AttemptSummary> {
    match outcome {
        CycleOutcome::Done { attempts, .. } | CycleOutcome::Stopped { attempts } => attempts,
        CycleOutcome::Busy => panic!("o ciclo não deveria encontrar outro worker"),
    }
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
        .fetch_one(pool)
        .await
        .unwrap()
}

// ---- Inicialização e encerramento

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn without_authorized_adapters_the_worker_starts_records_its_state_and_collects_nothing(
    pool: PgPool,
) {
    setup(&pool, &[]).await;
    let (worker, _stop) = worker(&pool, &[]);
    let outcome = worker.run_cycle().await.unwrap();
    assert_eq!(
        outcome,
        CycleOutcome::Done {
            attempts: vec![],
            recovered: 0
        }
    );
    let (state, finished): (String, bool) =
        sqlx::query_as("SELECT state, last_cycle_finished_at IS NOT NULL FROM worker_status")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((state.as_str(), finished), ("idle", true));
    assert_eq!(count(&pool, "SELECT count(*) FROM store_attempts").await, 0);
    // Nenhuma loja do catálogo tem coleta automática ligada por padrão.
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM stores WHERE adapter IS NOT NULL"
        )
        .await,
        0
    );
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn serve_stops_on_request_and_records_it(pool: PgPool) {
    setup(&pool, &[]).await;
    let (worker, stop) = worker(&pool, &[]);
    let task = tokio::spawn(async move { worker.serve().await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("o worker parou")
        .unwrap()
        .unwrap();
    let state: String = sqlx::query_scalar("SELECT state FROM worker_status")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, "stopped");
}

// ---- Coleta bem-sucedida, origem e publicação

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_successful_collection_verifies_every_offer_and_records_the_official_origin(
    pool: PgPool,
) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let mut changed = prices.clone();
    let (url, (price, stock)) = prices
        .iter()
        .find(|(_, (_, stock))| *stock == Some(true))
        .unwrap();
    changed.insert(url.clone(), (price - 1_000, *stock));
    let feed = Fixture::new("feed-teste", vec![Step::Reply(echo(changed))]);
    let (worker, _stop) = worker(&pool, &[Arc::clone(&feed)]);

    let summary = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(summary.outcome, AttemptOutcome::Success);
    assert_eq!(summary.report.offers_read, 26);
    assert_eq!(summary.report.offers_verified, 26);
    assert_eq!(summary.report.offers_updated, 1);
    assert_eq!(summary.report.offers_rejected, 0);
    assert_eq!(summary.report.offers_not_found, 0);
    // Coleta de hora em hora (RF-01).
    assert_eq!(retry_delay(&pool, KABUM).await, 3_600);
    let store = store_row(&pool, KABUM).await;
    assert_eq!(
        (
            store.status.as_str(),
            store.consecutive_failures,
            store.lease_token
        ),
        ("active", 0, None)
    );
    // A origem passa a ser o feed oficial, que vale 6 horas (RF-02); a Amazon continua manual.
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM offers o JOIN stores s ON s.id = o.store_id \
                      WHERE s.name = 'KaBuM!' AND o.origin = 'feed'"
        )
        .await,
        26
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM offers o JOIN stores s ON s.id = o.store_id \
                      WHERE s.name = 'Amazon Brasil' AND o.origin = 'manual'"
        )
        .await,
        11
    );
    let event: (String, i64) =
        sqlx::query_as("SELECT kind, attempt_id FROM offer_events WHERE kind = 'price_changed'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(event, ("price_changed".to_owned(), summary.attempt_id));
    let (outcome, verified, deadline_set): (String, i32, bool) = sqlx::query_as(
        "SELECT outcome, offers_verified, deadline_at IS NOT NULL FROM store_attempts WHERE id = $1",
    )
    .bind(summary.attempt_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (outcome.as_str(), verified, deadline_set),
        ("success", 26, true)
    );
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_validated_change_is_published_before_the_other_stores_finish(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-a"), (AMAZON, "feed-b")]).await;
    let kabum = current_offers(&pool, KABUM).await;
    let amazon = current_offers(&pool, AMAZON).await;
    let mut cheaper = kabum.clone();
    let (url, (price, stock)) = kabum
        .iter()
        .find(|(_, (_, stock))| *stock == Some(true))
        .unwrap();
    cheaper.insert(url.clone(), (price - 500, *stock));
    let gate = Arc::new(Notify::new());
    let first = Fixture::new("feed-a", vec![Step::Reply(echo(cheaper))]);
    let second = Fixture::new("feed-b", vec![Step::Gate(Arc::clone(&gate), echo(amazon))]);
    let (worker, _stop) = worker(&pool, &[first, second]);
    let revision_before = montae_db::published::current_revision(&pool).await.unwrap();
    let cycle = tokio::spawn(async move { worker.run_cycle().await });

    // Enquanto a segunda loja ainda coleta, a mudança da primeira já está publicada (RF-89).
    let url = url.clone();
    let expected = u64::try_from(price - 500).unwrap();
    let mut published = false;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        let catalog = montae_db::published::load_published(&pool).await.unwrap();
        if catalog.catalog.prices.iter().any(|offer| {
            offer.url.as_deref() == Some(url.as_str()) && offer.price_cents == expected
        }) {
            assert!(catalog.revision > revision_before);
            published = true;
            break;
        }
    }
    assert!(
        published,
        "a mudança não foi publicada antes do fim do ciclo"
    );
    assert!(!cycle.is_finished());
    gate.notify_one();
    let done = attempts(cycle.await.unwrap().unwrap());
    assert_eq!(done.len(), 2);
}

// ---- Uma loja por vez, e uma loja com problema não bloqueia as outras

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn stores_are_processed_one_at_a_time_and_a_failing_store_does_not_block_the_next(
    pool: PgPool,
) {
    setup(&pool, &[(KABUM, "feed-a"), (AMAZON, "feed-b")]).await;
    let amazon = current_offers(&pool, AMAZON).await;
    let first = Fixture::new(
        "feed-a",
        vec![Step::Reply(fails(SourceErrorKind::Temporary))],
    );
    let second = Fixture::new("feed-b", vec![Step::Reply(echo(amazon))]);
    let (worker, _stop) = worker(&pool, &[Arc::clone(&first), Arc::clone(&second)]);
    let done = attempts(worker.run_cycle().await.unwrap());
    assert_eq!(
        done.iter()
            .map(|attempt| (attempt.store.as_str(), attempt.outcome))
            .collect::<Vec<_>>(),
        [
            (KABUM, AttemptOutcome::Failure),
            (AMAZON, AttemptOutcome::Success)
        ]
    );
    let mut spans: Vec<(Instant, Instant)> = first.spans.lock().unwrap().clone();
    spans.extend(second.spans.lock().unwrap().iter().copied());
    spans.sort();
    assert!(spans[0].1 <= spans[1].0, "duas buscas ao mesmo tempo");
    // Falha com outra loja na fila: fim da fila, 15 min (RF-80; C-14, provisório).
    assert_eq!(retry_delay(&pool, KABUM).await, 15 * 60);
    let store = store_row(&pool, KABUM).await;
    assert_eq!(
        (store.status.as_str(), store.consecutive_failures),
        ("degraded", 1)
    );
    // Uma falha não tira as ofertas do ar (P-01): o dado vale até vencer pelo relógio.
    assert_eq!(published_offers(&pool, KABUM).await, 26);
    let (kind, detail): (String, String) = sqlx::query_as(
        "SELECT error_kind, error_detail FROM store_attempts WHERE outcome = 'failure'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (kind.as_str(), detail.as_str()),
        ("temporary", "falha simulada")
    );
}

// ---- Três falhas, suspensão, volta da loja e revalidação individual (RF-37 a RF-40, RF-80, RF-81)

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn three_failures_suspend_the_store_and_its_return_revalidates_offer_by_offer(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let feed = Fixture::new(
        "feed-teste",
        vec![
            Step::Reply(fails(SourceErrorKind::Temporary)),
            Step::Reply(fails(SourceErrorKind::InvalidResponse)),
            Step::Reply(fails(SourceErrorKind::Permanent)),
        ],
    );
    let (worker, _stop) = worker(&pool, &[Arc::clone(&feed)]);
    let mut delays = Vec::new();
    for _ in 0..3 {
        worker.run_cycle().await.unwrap();
        delays.push(retry_delay(&pool, KABUM).await);
        make_due(&pool, KABUM).await;
    }
    // Sozinha na fila: 2 h, 2 h; na terceira falha, só no dia seguinte (RF-80).
    assert_eq!(delays, [2 * 3_600, 2 * 3_600, 24 * 3_600]);
    let store = store_row(&pool, KABUM).await;
    assert_eq!(
        (store.status.as_str(), store.consecutive_failures),
        ("suspended", 3)
    );
    // Suspensão imediata: as ofertas continuam no banco com o último preço, fora do catálogo publicado.
    assert_eq!(published_offers(&pool, KABUM).await, 0);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM offers o JOIN stores s ON s.id = o.store_id \
                      WHERE s.name = 'KaBuM!' AND o.removed_at IS NULL"
        )
        .await,
        26
    );

    // A loja volta, mas só confirma 10 ofertas: as outras 16 continuam suspensas (RF-39, RF-40).
    feed.push(Step::Reply(echo_first(prices.clone(), 10)));
    let partial = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(partial.outcome, AttemptOutcome::Success);
    assert_eq!(partial.report.offers_reactivated, 10);
    assert_eq!(partial.report.offers_not_found, 16);
    assert_eq!(store_row(&pool, KABUM).await.status, "recovering");
    assert_eq!(published_offers(&pool, KABUM).await, 10);
    // Em recuperação, a loja volta a cada hora para revalidar as pendentes.
    assert_eq!(retry_delay(&pool, KABUM).await, 3_600);

    make_due(&pool, KABUM).await;
    feed.push(Step::Reply(echo(prices)));
    let full = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(full.report.offers_reactivated, 16);
    assert_eq!(store_row(&pool, KABUM).await.status, "active");
    assert_eq!(published_offers(&pool, KABUM).await, 26);
}

// ---- Timeout real, cancelamento e limite estendido (RF-76 a RF-78)

fn short_limits() -> SchedulePolicy {
    SchedulePolicy {
        attempt_limit: 300_000,
        long_attempt_limit: 600_000,
        ..SchedulePolicy::SPECIFIED
    }
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_hanging_source_is_cancelled_at_the_attempt_limit(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-a"), (AMAZON, "feed-b")]).await;
    let amazon = current_offers(&pool, AMAZON).await;
    let hanging = Fixture::new("feed-a", vec![Step::Hang]);
    let healthy = Fixture::new("feed-b", vec![Step::Reply(echo(amazon))]);
    let (worker, _stop) = worker_with(
        &pool,
        &[Arc::clone(&hanging), healthy],
        config(short_limits()),
    );
    let started = Instant::now();
    let done = attempts(worker.run_cycle().await.unwrap());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(
        done.iter()
            .map(|attempt| attempt.outcome)
            .collect::<Vec<_>>(),
        [AttemptOutcome::Timeout, AttemptOutcome::Success]
    );
    // A busca foi cancelada de fato, não abandonada em segundo plano.
    assert!(hanging.cancelled.load(Ordering::SeqCst));
    assert_eq!(done[0].report.error_kind.as_deref(), Some("timeout"));
    // Timeout conta como falha e manda a loja para o fim da fila (RF-76).
    assert_eq!(store_row(&pool, KABUM).await.consecutive_failures, 1);
    assert_eq!(retry_delay(&pool, KABUM).await, 15 * 60);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_source_that_blocks_its_thread_does_not_hold_the_worker(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let blocking = Fixture::new("feed-teste", vec![Step::Block(Duration::from_secs(2))]);
    let (worker, _stop) = worker_with(&pool, &[blocking], config(short_limits()));
    let started = Instant::now();
    let done = attempts(worker.run_cycle().await.unwrap());
    // O worker segue no limite; a thread presa termina sozinha depois (contrato do adaptador).
    assert!(
        started.elapsed() < Duration::from_millis(1_800),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(done[0].outcome, AttemptOutcome::Timeout);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_lone_problematic_store_may_insist_longer_and_then_backs_off(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    sqlx::query("UPDATE stores SET consecutive_failures = 1, status = 'degraded' WHERE name = $1")
        .bind(KABUM)
        .execute(&pool)
        .await
        .unwrap();
    let feed = Fixture::new("feed-teste", vec![Step::Hang, Step::Hang]);
    let (worker, _stop) = worker_with(&pool, &[Arc::clone(&feed)], config(short_limits()));
    let mut delays = Vec::new();
    let mut limits = Vec::new();
    for _ in 0..2 {
        let started = Instant::now();
        attempts(worker.run_cycle().await.unwrap());
        limits.push(started.elapsed());
        delays.push(retry_delay(&pool, KABUM).await);
        make_due(&pool, KABUM).await;
    }
    // Sozinha e problemática: limite estendido (RF-77), maior que o normal de 300 ms.
    assert!(
        limits
            .iter()
            .all(|elapsed| *elapsed >= Duration::from_millis(550)),
        "{limits:?}"
    );
    // Depois de bater no limite estendido, o backoff dobra: 2 h, depois 4 h (RF-78).
    assert_eq!(delays, [2 * 3_600, 4 * 3_600]);
    assert_eq!(store_row(&pool, KABUM).await.long_attempt_streak, 2);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_long_attempt_keeps_the_worker_heartbeat_fresh(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let feed = Fixture::new("feed-teste", vec![Step::Hang]);
    let mut settings = config(SchedulePolicy {
        attempt_limit: 1_500_000,
        long_attempt_limit: 3_000_000,
        ..SchedulePolicy::SPECIFIED
    });
    settings.lease_renew_every = Duration::from_millis(200);
    let (worker, _stop) = worker_with(&pool, &[feed], settings);
    let cycle = tokio::spawn(async move { worker.run_cycle().await });
    let beat = || {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (f64, String, bool)>(
                "SELECT extract(epoch FROM heartbeat_at)::float8, state, current_store_id IS NOT NULL \
                 FROM worker_status",
            )
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    tokio::time::sleep(Duration::from_millis(500)).await;
    let first = beat().await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    let second = beat().await;
    // Durante a busca, o sinal de vida avança com a renovação do lease: o worker não parece parado.
    assert!(second.0 > first.0, "{first:?} {second:?}");
    assert_eq!((second.1.as_str(), second.2), ("collecting", true));
    let done = attempts(cycle.await.unwrap().unwrap());
    assert_eq!(done[0].outcome, AttemptOutcome::Timeout);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_stop_request_cancels_the_running_attempt_without_blaming_the_store(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let feed = Fixture::new("feed-teste", vec![Step::Hang]);
    let (worker, stop) = worker(&pool, &[Arc::clone(&feed)]);
    let cycle = tokio::spawn(async move { worker.run_cycle().await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    stop.send(true).unwrap();
    let outcome = tokio::time::timeout(Duration::from_secs(5), cycle)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let CycleOutcome::Stopped { attempts } = outcome else {
        panic!("esperava parada: {outcome:?}");
    };
    assert_eq!(attempts[0].outcome, AttemptOutcome::Interrupted);
    assert_eq!(attempts[0].report.error_kind.as_deref(), Some("shutdown"));
    assert!(feed.cancelled.load(Ordering::SeqCst));
    let store = store_row(&pool, KABUM).await;
    assert_eq!(
        (
            store.consecutive_failures,
            store.lease_token,
            store.last_attempt_outcome.as_deref()
        ),
        (0, None, Some("interrupted"))
    );
}

// ---- Reinício, abandono e exclusão mútua (PT-02, CA-08, RF-75)

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn an_abandoned_attempt_is_recovered_after_the_lease_expires(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    // Um worker reivindica a loja e morre sem terminar.
    let adapters = vec!["feed-teste".to_owned()];
    let dead = claim_next(
        &pool,
        &adapters,
        "worker-que-morreu",
        Duration::from_secs(1),
        &SchedulePolicy::SPECIFIED,
    )
    .await
    .unwrap()
    .unwrap();
    // Enquanto o lease vale, ninguém pega a loja.
    assert!(
        claim_next(
            &pool,
            &adapters,
            "outro",
            Duration::from_secs(30),
            &SchedulePolicy::SPECIFIED
        )
        .await
        .unwrap()
        .is_none()
    );
    tokio::time::sleep(Duration::from_millis(1_100)).await;

    let prices = current_offers(&pool, KABUM).await;
    let feed = Fixture::new("feed-teste", vec![Step::Reply(echo(prices))]);
    let (worker, _stop) = worker(&pool, &[feed]);
    let CycleOutcome::Done {
        attempts,
        recovered,
    } = worker.run_cycle().await.unwrap()
    else {
        panic!("ciclo incompleto");
    };
    assert_eq!(recovered, 1);
    assert_eq!(attempts[0].outcome, AttemptOutcome::Success);
    let (outcome, kind): (String, String) =
        sqlx::query_as("SELECT outcome, error_kind FROM store_attempts WHERE id = $1")
            .bind(dead.attempt_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (outcome.as_str(), kind.as_str()),
        ("interrupted", "lease_expired")
    );
    // A interrupção foi do worker, não da loja.
    assert_eq!(store_row(&pool, KABUM).await.consecutive_failures, 0);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM store_attempts WHERE outcome = 'running'"
        )
        .await,
        0
    );
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_second_worker_does_nothing_while_the_first_holds_the_lock(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let held = try_worker_lock(&pool, WORKER_LOCK_KEY)
        .await
        .unwrap()
        .unwrap();
    let feed = Fixture::new(
        "feed-teste",
        vec![Step::Reply(echo(current_offers(&pool, KABUM).await))],
    );
    let (worker, _stop) = worker(&pool, &[Arc::clone(&feed)]);
    assert_eq!(worker.run_cycle().await.unwrap(), CycleOutcome::Busy);
    assert_eq!(feed.calls.load(Ordering::SeqCst), 0);
    held.release().await;
    assert_eq!(attempts(worker.run_cycle().await.unwrap()).len(), 1);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn two_concurrent_cycles_process_each_store_once(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let feed = Fixture::new(
        "feed-teste",
        vec![Step::Reply(echo(prices.clone())), Step::Reply(echo(prices))],
    );
    let (first, _a) = worker(&pool, &[Arc::clone(&feed)]);
    let (second, _b) = worker(&pool, &[Arc::clone(&feed)]);
    let (left, right) = tokio::join!(first.run_cycle(), second.run_cycle());
    let outcomes = [left.unwrap(), right.unwrap()];
    let busy = outcomes
        .iter()
        .filter(|outcome| **outcome == CycleOutcome::Busy)
        .count();
    let processed: usize = outcomes
        .iter()
        .map(|outcome| match outcome {
            CycleOutcome::Done { attempts, .. } => attempts.len(),
            _ => 0,
        })
        .sum();
    // Ou um saiu sem agir, ou o segundo achou a loja já coletada: nunca duas coletas da mesma loja.
    assert_eq!(processed, 1, "{outcomes:?}");
    assert!(busy <= 1);
    assert_eq!(feed.calls.load(Ordering::SeqCst), 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM store_attempts").await, 1);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn concurrent_claims_never_take_the_same_store(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let adapters = vec!["feed-teste".to_owned()];
    let policy = SchedulePolicy::SPECIFIED;
    let lease = Duration::from_secs(30);
    let (left, right) = tokio::join!(
        claim_next(&pool, &adapters, "a", lease, &policy),
        claim_next(&pool, &adapters, "b", lease, &policy),
    );
    let claims = [left.unwrap(), right.unwrap()];
    assert_eq!(claims.iter().filter(|claim| claim.is_some()).count(), 1);
    // E o banco recusa uma segunda tentativa em andamento para a mesma loja, venha de onde vier.
    let error = sqlx::query(
        "INSERT INTO store_attempts (store_id, started_at) SELECT id, now() FROM stores WHERE name = $1",
    )
    .bind(KABUM)
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(
        error.to_string().contains("store_attempts_one_running"),
        "{error}"
    );
    assert_eq!(recover_abandoned(&pool).await.unwrap(), 0);
}

// ---- Idempotência, preço suspeito e dados que a fonte entrega mal

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn repeating_the_same_reading_changes_nothing(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let (url, (price, stock)) = prices
        .iter()
        .find(|(_, (_, stock))| *stock == Some(true))
        .unwrap();
    let reading = found(url, price - 700, Some("BRL"), *stock);
    let feed = Fixture::new(
        "feed-teste",
        vec![
            Step::Reply(batch(vec![reading.clone()])),
            Step::Reply(batch(vec![reading])),
        ],
    );
    let (worker, _stop) = worker(&pool, &[feed]);
    let first = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(first.report.offers_updated, 1);
    let history = (
        count(&pool, "SELECT count(*) FROM offer_events").await,
        count(&pool, "SELECT count(*) FROM price_points").await,
    );
    let revision = montae_db::published::current_revision(&pool).await.unwrap();
    make_due(&pool, KABUM).await;
    let second = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(second.outcome, AttemptOutcome::Success);
    assert_eq!(
        (second.report.offers_updated, second.report.offers_verified),
        (0, 0)
    );
    assert_eq!(
        (
            count(&pool, "SELECT count(*) FROM offer_events").await,
            count(&pool, "SELECT count(*) FROM price_points").await,
        ),
        history
    );
    // Nada publicado mudou: a fila e as tentativas não mexem na revisão do catálogo.
    assert_eq!(
        montae_db::published::current_revision(&pool).await.unwrap(),
        revision
    );
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_suspect_price_is_held_with_its_reference_for_later_review(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let (url, (price, stock)) = prices
        .iter()
        .find(|(_, (_, stock))| *stock == Some(true))
        .unwrap();
    let feed = Fixture::new(
        "feed-teste",
        vec![Step::Reply(batch(vec![found(
            url,
            price * 4 / 10,
            Some("BRL"),
            *stock,
        )]))],
    );
    let (worker, _stop) = worker(&pool, &[feed]);
    let summary = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(summary.report.offers_suspected, 1);
    assert_eq!(summary.report.offers_verified, 0);
    assert_eq!(published_offers(&pool, KABUM).await, 25);
    // O preço aceito no momento da suspeita fica no evento, para medir falsos positivos (C-05).
    let (suspect, reference): (i64, i64) = sqlx::query_as(
        "SELECT price_cents, reference_price_cents FROM offer_events WHERE kind = 'suspected'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((suspect, reference), (price * 4 / 10, *price));
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn malformed_items_are_rejected_with_reasons_and_unknown_stock_stays_unknown(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let mut urls: Vec<(&String, &(i64, Option<bool>))> = prices.iter().collect();
    urls.sort();
    let price_of = |index: usize| urls[index].1.0;
    let url = |index: usize| urls[index].0.as_str();
    let items = vec![
        // Preço sem moeda, moeda desconhecida, moeda de outra oferta, preço inválido.
        found(url(0), price_of(0), None, Some(true)),
        found(url(1), price_of(1), Some("BTC"), Some(true)),
        found(url(2), price_of(2), Some("USD"), Some(true)),
        found(url(3), -10, Some("BRL"), Some(true)),
        SourceItem {
            external_id: None,
            url: Some(url(4).to_owned()),
            result: ItemResult::Invalid("campo price ilegível".to_owned()),
        },
        // Sem informação de estoque: continua desconhecido, nunca vira "em estoque" (RF-03).
        found(url(5), price_of(5), Some("BRL"), None),
        // Item que não corresponde a nenhuma oferta do catálogo.
        found(
            "https://loja.example/produto-desconhecido",
            1_000,
            Some("BRL"),
            Some(true),
        ),
    ];
    let feed = Fixture::new("feed-teste", vec![Step::Reply(batch(items))]);
    let (worker, _stop) = worker(&pool, &[feed]);
    let summary = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(summary.outcome, AttemptOutcome::Success);
    assert_eq!(summary.report.offers_read, 7);
    assert_eq!(summary.report.offers_rejected, 5);
    assert_eq!(summary.report.offers_unmatched, 1);
    assert_eq!(summary.report.offers_verified, 1);
    // As 20 ofertas não trazidas ficam com o dado anterior (RF-16) e são registradas.
    assert_eq!(summary.report.offers_not_found, 20);
    let reasons: Vec<String> = sqlx::query_scalar(
        "SELECT reason FROM collection_issues WHERE kind = 'rejected' ORDER BY reason",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        reasons,
        [
            "currency_mismatch",
            "invalid_item",
            "invalid_price",
            "missing_currency",
            "unknown_currency"
        ]
    );
    let raw: (Option<i64>, Option<String>) = sqlx::query_as(
        "SELECT price_cents, currency FROM collection_issues WHERE reason = 'unknown_currency'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(raw, (Some(price_of(1)), Some("BTC".to_owned())));
    let stock: Option<bool> = sqlx::query_scalar("SELECT in_stock FROM offers WHERE url = $1")
        .bind(url(5))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stock, None);
    // As ofertas recusadas não mudaram.
    let unchanged: (i64, String) =
        sqlx::query_as("SELECT price_cents, origin FROM offers WHERE url = $1")
            .bind(url(1))
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(unchanged, (price_of(1), "manual".to_owned()));
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn an_empty_batch_is_a_source_failure_and_marks_nothing_sold_out(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let feed = Fixture::new("feed-teste", vec![Step::Reply(batch(vec![]))]);
    let (worker, _stop) = worker(&pool, &[feed]);
    let summary = attempts(worker.run_cycle().await.unwrap()).remove(0);
    assert_eq!(summary.outcome, AttemptOutcome::Failure);
    assert_eq!(
        summary.report.error_kind.as_deref(),
        Some("invalid_response")
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM offer_events").await, 0);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM collection_issues").await,
        0
    );
}

// ---- Banco indisponível e falha parcial

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn an_unavailable_database_stops_the_cycle_without_partial_writes(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    // Pool independente para o worker, que o adaptador fecha no meio da coleta.
    let worker_pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(3)
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .unwrap();
    let prices = current_offers(&pool, KABUM).await;
    let started = Arc::new(Notify::new());
    let resume = Arc::new(Notify::new());
    let feed = Fixture::new(
        "feed-teste",
        vec![Step::Pause {
            started: Arc::clone(&started),
            resume: Arc::clone(&resume),
            reply: echo(prices),
        }],
    );
    let mut settings = config(SchedulePolicy::SPECIFIED);
    settings.lease = Duration::from_secs(1);
    settings.lease_renew_every = Duration::from_secs(60);
    let (worker, _stop) = worker_with(&worker_pool, &[feed], settings);
    let cycle = tokio::spawn(async move { worker.run_cycle().await });
    // O banco cai enquanto a fonte responde.
    started.notified().await;
    worker_pool.close().await;
    resume.notify_one();
    assert!(cycle.await.unwrap().is_err());
    // Nada pela metade: nenhuma oferta, evento ou ponto gravado, e a tentativa fica aberta até o lease vencer.
    assert_eq!(count(&pool, "SELECT count(*) FROM offer_events").await, 0);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM offers WHERE origin = 'feed'").await,
        0
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM store_attempts WHERE outcome = 'running'"
        )
        .await,
        1
    );
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    assert_eq!(recover_abandoned(&pool).await.unwrap(), 1);
    assert_eq!(store_row(&pool, KABUM).await.consecutive_failures, 0);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_database_failure_on_one_offer_keeps_the_committed_ones_and_is_recorded(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    let prices = current_offers(&pool, KABUM).await;
    let mut ordered: Vec<(String, (i64, Option<bool>))> = prices.into_iter().collect();
    ordered.sort();
    // Falha simulada do banco na gravação da terceira oferta.
    let failing_url = ordered[2].0.clone();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION falha_simulada() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN RAISE EXCEPTION 'falha simulada do banco'; END $$; \
         CREATE TRIGGER falha_simulada BEFORE UPDATE ON offers FOR EACH ROW \
         WHEN (OLD.url = '{}') EXECUTE FUNCTION falha_simulada();",
        failing_url.replace('\'', "''")
    )))
    .execute(&pool)
    .await
    .unwrap();
    let items: Vec<SourceItem> = ordered
        .iter()
        .take(5)
        .map(|(url, (price, stock))| found(url, price - 100, Some("BRL"), *stock))
        .collect();
    let feed = Fixture::new("feed-teste", vec![Step::Reply(batch(items))]);
    let (worker, _stop) = worker(&pool, &[feed]);
    let summary = attempts(worker.run_cycle().await.unwrap()).remove(0);
    // Não é culpa da loja; a tentativa registra a falha do banco e o ciclo para.
    assert_eq!(summary.outcome, AttemptOutcome::Interrupted);
    assert_eq!(summary.report.error_kind.as_deref(), Some("database"));
    assert_eq!(summary.report.offers_updated, 2);
    let price = |url: String| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>("SELECT price_cents FROM offers WHERE url = $1")
                .bind(url)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    // As duas primeiras foram gravadas por inteiro; a terceira e as seguintes ficaram como estavam.
    assert_eq!(price(ordered[0].0.clone()).await, ordered[0].1.0 - 100);
    assert_eq!(price(ordered[1].0.clone()).await, ordered[1].1.0 - 100);
    for (url, (original, _)) in ordered.iter().skip(2).take(3) {
        assert_eq!(price(url.clone()).await, *original);
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM offer_events").await, 2);
    assert_eq!(store_row(&pool, KABUM).await.consecutive_failures, 0);
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn the_status_report_shows_lag_and_the_worker_state(pool: PgPool) {
    setup(&pool, &[(KABUM, "feed-teste")]).await;
    sqlx::query("UPDATE stores SET next_attempt_at = now() - interval '2 hours' WHERE name = $1")
        .bind(KABUM)
        .execute(&pool)
        .await
        .unwrap();
    let report = montae_db::queue::queue_report(&pool).await.unwrap();
    assert!(
        report.lag() >= 2 * MICROS_PER_HOUR - 1_000_000,
        "{}",
        report.lag()
    );
    assert!(report.worker.is_none());
    let prices = current_offers(&pool, KABUM).await;
    let (worker, _stop) = worker(
        &pool,
        &[Fixture::new("feed-teste", vec![Step::Reply(echo(prices))])],
    );
    worker.run_cycle().await.unwrap();
    let report = montae_db::queue::queue_report(&pool).await.unwrap();
    assert_eq!(report.lag(), 0);
    let kabum = report
        .stores
        .iter()
        .find(|store| store.name == KABUM)
        .unwrap();
    assert_eq!(kabum.last_attempt_outcome.as_deref(), Some("success"));
    assert_eq!(kabum.last_offers_verified, Some(26));
    assert!(kabum.last_attempt_duration_ms.is_some());
    assert_eq!(report.worker.unwrap().state, "idle");
}
