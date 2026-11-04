//! Ciclo de vida das ofertas no banco: importação com histórico, preço suspeito, saída e volta, loja
//! suspensa e recuperação, revisão do catálogo, concorrência, migrações e proteções do esquema.
//!
//! Os instantes das observações ficam em 01/11/2026 e na madrugada de 02/11/2026 (UTC): sempre antes do
//! relógio do banco, que recusa observação no futuro.

use std::path::Path;

use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::catalog::{Catalog, CatalogParts, MICROS_PER_DAY};
use montae_core::domain::enums::Currency;
use montae_core::domain::price::{PriceRecord, parse_utc_micros};
use montae_core::lifecycle::history::{Period, SeriesPoint, build};
use montae_core::lifecycle::offer::{
    Observation, ObservationError, ObservationKind, OfferStatus, StatusReason,
};
use montae_core::lifecycle::store::{AttemptOutcome, StoreStatus};
use montae_db::MIGRATOR;
use montae_db::export::export_catalog;
use montae_db::history::load_component_history;
use montae_db::import::import_catalog;
use montae_db::lifecycle::{
    AttemptReport, finish_attempt, record_observation, start_attempt, withdraw_offer,
};
use montae_db::published::{ComponentStatus, current_revision, load_published};
use montae_db::schema::{SchemaStatus, check_schema};
use montae_db::{DbError, migrate};
use sqlx::PgPool;

const FIRST: &str = "cpu-intel-xeon-e5-2650-v4";

fn real_catalog() -> Catalog {
    load_catalog_or_unavailable(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/catalog.json"),
    )
    .unwrap()
}

fn rebuild(catalog: &Catalog, prices: Vec<PriceRecord>) -> Catalog {
    Catalog::new(CatalogParts {
        components: catalog.components.clone(),
        prices,
        format_version: catalog.format_version,
        updated_at: catalog.updated_at.clone(),
        ..CatalogParts::default()
    })
    .unwrap()
}

/// O catálogo real com a primeira oferta (a CPU Xeon na KaBuM!, R$ 699,99 em estoque, verificada em
/// 01/11/2026 13:45:17 UTC) observada de novo.
fn observed(catalog: &Catalog, price_cents: u64, in_stock: Option<bool>, at: &str) -> Catalog {
    let mut prices = catalog.prices.clone();
    let first = &prices[0];
    assert_eq!(first.component_id, FIRST);
    let mut next = PriceRecord::new(
        first.component_id.clone(),
        first.store.clone(),
        price_cents,
        first.currency,
        at,
        first.source.clone(),
    );
    next.url = first.url.clone();
    next.in_stock = in_stock;
    next.origin = first.origin;
    next.note = first.note.clone();
    prices[0] = next;
    rebuild(catalog, prices)
}

fn micros(text: &str) -> i64 {
    parse_utc_micros(text).unwrap()
}

async fn offer_id(pool: &PgPool, component_id: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM offers WHERE component_id = $1")
        .bind(component_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn events(pool: &PgPool, offer: i64) -> Vec<(String, Option<i64>)> {
    sqlx::query_as(
        "SELECT kind, price_cents FROM offer_events WHERE offer_id = $1 ORDER BY occurred_at, id",
    )
    .bind(offer)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// `(dia, primeiro, último)` de cada ponto da oferta.
async fn points(pool: &PgPool, offer: i64) -> Vec<(String, i64, i64)> {
    sqlx::query_as(
        "SELECT day::text, first_price_cents, last_price_cents FROM price_points \
         WHERE offer_id = $1 ORDER BY day",
    )
    .bind(offer)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn published_price(catalog: &Catalog, component_id: &str) -> Option<u64> {
    catalog
        .price_for(component_id, Currency::Brl)
        .map(|price| price.price_cents)
}

async fn db_now(pool: &PgPool) -> i64 {
    let now: time::OffsetDateTime = sqlx::query_scalar("SELECT now()")
        .fetch_one(pool)
        .await
        .unwrap();
    i64::try_from(now.unix_timestamp_nanos() / 1_000).unwrap()
}

async fn digest(pool: &PgPool) -> Vec<String> {
    let mut out = Vec::new();
    for table in [
        "catalog_info",
        "components",
        "stores",
        "offers",
        "offer_events",
        "price_points",
    ] {
        let rows: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT string_agg(t::text, '\n' ORDER BY t::text) FROM {table} t"
        )))
        .fetch_one(pool)
        .await
        .unwrap();
        out.push(format!("{table}: {}", rows.unwrap_or_default()));
    }
    out
}

// ---- Primeira importação e repetição

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_first_import_starts_the_history_of_every_offer_on_sale(pool: PgPool) {
    let catalog = real_catalog();
    let report = import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(report.offers_inserted, 37);
    // RF-29: as 5 ofertas esgotadas não começam linha; as outras 32 ganham o primeiro ponto.
    assert_eq!(report.price_points_written, 32);
    assert_eq!(report.events_written, 0);

    let again = import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!((again.price_points_written, again.events_written), (0, 0));
    assert_eq!(again.offers_unchanged, 37);
}

// ---- RF-27 e RF-28: mudanças de preço e dia civil de São Paulo (P-04)

#[sqlx::test(migrator = "MIGRATOR")]
async fn several_changes_in_a_day_keep_the_first_and_the_last(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;

    for (price, at) in [
        (66_999, "2026-11-01T15:00:00Z"),
        (64_999, "2026-11-01T18:00:00Z"),
        // 02:30 UTC ainda é 01/11 em São Paulo (23:30).
        (65_999, "2026-11-02T02:30:00Z"),
    ] {
        let report = import_catalog(&pool, &observed(&catalog, price, Some(true), at))
            .await
            .unwrap();
        assert_eq!(report.price_points_written, 1);
    }
    // 03:30 UTC já é 02/11 em São Paulo: novo dia.
    import_catalog(
        &pool,
        &observed(&catalog, 65_999, Some(true), "2026-11-02T03:30:00Z"),
    )
    .await
    .unwrap();
    import_catalog(
        &pool,
        &observed(&catalog, 63_999, Some(true), "2026-11-02T04:00:00Z"),
    )
    .await
    .unwrap();

    assert_eq!(
        points(&pool, offer).await,
        [
            ("2026-11-01".to_owned(), 69_999, 65_999),
            ("2026-11-02".to_owned(), 63_999, 63_999),
        ]
    );
    // Todo preço novo fica nos eventos; o mesmo preço verificado de novo, não (RF-27).
    let prices: Vec<Option<i64>> = events(&pool, offer)
        .await
        .into_iter()
        .map(|(kind, price)| {
            assert_eq!(kind, "price_changed");
            price
        })
        .collect();
    assert_eq!(
        prices,
        [Some(66_999), Some(64_999), Some(65_999), Some(63_999)]
    );
    let published = load_published(&pool).await.unwrap();
    assert_eq!(published_price(&published.catalog, FIRST), Some(63_999));
    let price = published.catalog.price_for(FIRST, Currency::Brl).unwrap();
    assert_eq!(price.last_updated_iso8601, "2026-11-02T04:00:00Z");
}

// ---- RF-29 e RF-30: indisponibilidade e volta

#[sqlx::test(migrator = "MIGRATOR")]
async fn selling_out_and_coming_back_breaks_and_resumes_the_line(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;
    import_catalog(
        &pool,
        &observed(&catalog, 69_999, Some(false), "2026-11-01T15:00:00Z"),
    )
    .await
    .unwrap();
    // Esgotada continua publicada, mas como indisponível: o motor não a recomenda (CA-04).
    let published = load_published(&pool).await.unwrap();
    let price = published.catalog.price_for(FIRST, Currency::Brl).unwrap();
    assert_eq!(price.in_stock, Some(false));

    import_catalog(
        &pool,
        &observed(&catalog, 69_999, Some(true), "2026-11-01T20:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(
        events(&pool, offer).await,
        [
            ("became_unavailable".to_owned(), None),
            ("became_available".to_owned(), Some(69_999)),
        ]
    );

    // O gráfico mostra a interrupção e a volta.
    let history = load_component_history(&pool, FIRST).await.unwrap().unwrap();
    let now = micros("2026-11-02T00:00:00Z");
    let chart = build(
        &[history.offers[0].history.clone()],
        Period::All,
        now,
        7 * MICROS_PER_DAY,
    );
    assert_eq!(
        chart.offers[0],
        [
            SeriesPoint {
                at: micros("2026-11-01T13:45:17Z"),
                price_cents: Some(69_999)
            },
            SeriesPoint {
                at: micros("2026-11-01T15:00:00Z"),
                price_cents: None
            },
            SeriesPoint {
                at: micros("2026-11-01T20:00:00Z"),
                price_cents: Some(69_999)
            },
            SeriesPoint {
                at: now,
                price_cents: Some(69_999)
            },
        ]
    );
}

// ---- RF-17 a RF-19: preço suspeito

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_suspect_price_leaves_the_catalog_until_confirmed(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;

    let report = import_catalog(
        &pool,
        &observed(&catalog, 29_999, Some(true), "2026-11-01T15:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(report.offers_suspected, 1);
    assert_eq!(report.price_points_written, 0);
    let published = load_published(&pool).await.unwrap();
    assert_eq!(published_price(&published.catalog, FIRST), None);
    // O arquivo exportado também não traz a oferta suspensa.
    assert!(
        export_catalog(&pool)
            .await
            .unwrap()
            .prices_of(FIRST)
            .next()
            .is_none()
    );
    let history = load_component_history(&pool, FIRST).await.unwrap().unwrap();
    assert_eq!(history.offers[0].status.status, OfferStatus::Suspended);
    assert_eq!(
        history.offers[0].status.reason,
        Some(StatusReason::SuspectPrice)
    );

    // Reimportar o arquivo antigo não traz o preço anterior de volta: a observação é mais antiga.
    let older = import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(older.offers_older, 1);

    // Mesmo preço 1 hora depois: segue suspensa (RF-18); 2 horas depois: vira o novo normal.
    import_catalog(
        &pool,
        &observed(&catalog, 29_999, Some(true), "2026-11-01T16:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(
        published_price(&load_published(&pool).await.unwrap().catalog, FIRST),
        None
    );
    let resolved = import_catalog(
        &pool,
        &observed(&catalog, 29_999, Some(true), "2026-11-01T17:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(resolved.offers_resolved, 1);
    assert_eq!(
        published_price(&load_published(&pool).await.unwrap().catalog, FIRST),
        Some(29_999)
    );
    assert_eq!(
        events(&pool, offer).await,
        [
            ("suspected".to_owned(), Some(29_999)),
            ("reactivated".to_owned(), Some(29_999)),
            ("price_changed".to_owned(), Some(29_999)),
        ]
    );
    // O preço suspeito só entra no gráfico quando confirmado.
    assert_eq!(
        points(&pool, offer).await,
        [("2026-11-01".to_owned(), 69_999, 29_999)]
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_suspended_offer_missing_from_an_exported_file_stays(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    import_catalog(
        &pool,
        &observed(&catalog, 29_999, Some(true), "2026-11-01T15:00:00Z"),
    )
    .await
    .unwrap();
    // O arquivo exportado não traz a oferta suspensa; reimportá-lo não a tira do catálogo.
    let exported = export_catalog(&pool).await.unwrap();
    let report = import_catalog(&pool, &exported).await.unwrap();
    assert_eq!(report.offers_removed, 0);
    let (removed, suspect): (Option<time::OffsetDateTime>, Option<i64>) = sqlx::query_as(
        "SELECT removed_at, suspect_price_cents FROM offers WHERE component_id = $1",
    )
    .bind(FIRST)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((removed, suspect), (None, Some(29_999)));
}

// ---- Dados que não podem entrar: nada muda

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_conflicting_or_future_observation_refuses_the_whole_import(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let before = digest(&pool).await;

    // Mesmo instante da verificação registrada, com outro preço.
    let conflict = observed(&catalog, 70_000, Some(true), "2026-11-01T13:45:17Z");
    let error = import_catalog(&pool, &conflict).await.unwrap_err();
    assert!(
        matches!(
            error,
            DbError::Observation {
                error: ObservationError::Conflict,
                ..
            }
        ),
        "{error}"
    );
    assert_eq!(digest(&pool).await, before);

    let future = observed(&catalog, 69_999, Some(true), "2099-01-01T00:00:00Z");
    let error = import_catalog(&pool, &future).await.unwrap_err();
    assert!(error.to_string().contains("futuro"), "{error}");
    assert_eq!(digest(&pool).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_note_can_be_corrected_without_a_new_verification(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let mut prices = catalog.prices.clone();
    prices[0].note = Some("Nota corrigida.".to_owned());
    let report = import_catalog(&pool, &rebuild(&catalog, prices))
        .await
        .unwrap();
    assert_eq!(report.offers_updated, 1);
    assert_eq!((report.events_written, report.price_points_written), (0, 0));
    let note: Option<String> =
        sqlx::query_scalar("SELECT note FROM offers WHERE component_id = $1")
            .bind(FIRST)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(note.as_deref(), Some("Nota corrigida."));
}

// ---- Revisão do catálogo (RF-89, PT-03)

#[sqlx::test(migrator = "MIGRATOR")]
async fn only_real_changes_move_the_revision(pool: PgPool) {
    assert_eq!(current_revision(&pool).await.unwrap(), 0);
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let first = current_revision(&pool).await.unwrap();
    assert!(first >= 1);
    import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(current_revision(&pool).await.unwrap(), first);

    let offer = offer_id(&pool, FIRST).await;
    let observation = Observation {
        price_cents: 69_999,
        currency: Currency::Brl,
        in_stock: Some(true),
        observed_at: micros("2026-11-01T20:00:00Z"),
    };
    assert_eq!(
        record_observation(&pool, offer, &observation, None)
            .await
            .unwrap(),
        ObservationKind::Unchanged
    );
    let second = current_revision(&pool).await.unwrap();
    assert!(second > first);
    // A mesma observação de novo não muda nada, nem a revisão.
    assert_eq!(
        record_observation(&pool, offer, &observation, None)
            .await
            .unwrap(),
        ObservationKind::Repeated
    );
    assert_eq!(current_revision(&pool).await.unwrap(), second);
    let published = load_published(&pool).await.unwrap();
    assert_eq!(published.revision, second);
    // A verificação aceita mais recente vira a data do catálogo.
    assert_eq!(
        published.catalog.updated_at.as_deref(),
        Some("2026-11-01T20:00:00Z")
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_newer_catalog_date_alone_moves_the_revision(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let before = current_revision(&pool).await.unwrap();
    let mut newer = rebuild(&catalog, catalog.prices.clone());
    newer.updated_at = Some("2026-11-01T23:00:00Z".to_owned());
    import_catalog(&pool, &newer).await.unwrap();
    let after = current_revision(&pool).await.unwrap();
    assert!(after > before);
    assert_eq!(
        load_published(&pool)
            .await
            .unwrap()
            .catalog
            .updated_at
            .as_deref(),
        Some("2026-11-01T23:00:00Z")
    );
    // Um arquivo mais antigo não faz a data voltar nem move a revisão.
    import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(current_revision(&pool).await.unwrap(), after);
}

// ---- Coleta automática futura: loja suspensa, recuperação e validação individual (RF-37 a RF-40)

async fn store_id(pool: &PgPool, name: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM stores WHERE name = $1")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn attempt(pool: &PgPool, store: i64, outcome: AttemptOutcome) -> StoreStatus {
    let id = start_attempt(pool, store).await.unwrap();
    finish_attempt(pool, id, outcome, &AttemptReport::default())
        .await
        .unwrap()
        .status
}

fn kabum_offers(catalog: &Catalog) -> usize {
    catalog
        .prices
        .iter()
        .filter(|price| price.store == "KaBuM!")
        .count()
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_suspended_store_returns_offer_by_offer(pool: PgPool) {
    import_catalog(&pool, &real_catalog()).await.unwrap();
    let kabum = store_id(&pool, "KaBuM!").await;
    assert_eq!(
        kabum_offers(&load_published(&pool).await.unwrap().catalog),
        26
    );

    assert_eq!(
        attempt(&pool, kabum, AttemptOutcome::Failure).await,
        StoreStatus::Degraded
    );
    assert_eq!(
        attempt(&pool, kabum, AttemptOutcome::Interrupted).await,
        StoreStatus::Degraded
    );
    // Uma loja com falha ainda publica o último dado válido (P-01).
    assert_eq!(
        kabum_offers(&load_published(&pool).await.unwrap().catalog),
        26
    );
    assert_eq!(
        attempt(&pool, kabum, AttemptOutcome::Timeout).await,
        StoreStatus::Degraded
    );
    assert_eq!(
        attempt(&pool, kabum, AttemptOutcome::Failure).await,
        StoreStatus::Suspended
    );
    // RF-81: suspensão imediata de todas as ofertas da loja, mesmo com o dado dentro da validade.
    assert_eq!(
        kabum_offers(&load_published(&pool).await.unwrap().catalog),
        0
    );

    // A loja volta: a tentativa atual valida uma oferta; as outras 25 aguardam (RF-39, RF-40).
    let id = start_attempt(&pool, kabum).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;
    let now = db_now(&pool).await;
    let check = |at| Observation {
        price_cents: 69_999,
        currency: Currency::Brl,
        in_stock: Some(true),
        observed_at: at,
    };
    record_observation(&pool, offer, &check(now), Some(id))
        .await
        .unwrap();
    let state = finish_attempt(
        &pool,
        id,
        AttemptOutcome::Success,
        &AttemptReport::default(),
    )
    .await
    .unwrap();
    assert_eq!(state.status, StoreStatus::Recovering);
    let published = load_published(&pool).await.unwrap();
    assert_eq!(kabum_offers(&published.catalog), 1);
    assert!(published_price(&published.catalog, FIRST).is_some());
    let waiting: String = sqlx::query_scalar(
        "SELECT component_id FROM offers WHERE store_id = $1 AND id <> $2 ORDER BY id LIMIT 1",
    )
    .bind(kabum)
    .bind(offer)
    .fetch_one(&pool)
    .await
    .unwrap();
    let history = load_component_history(&pool, &waiting)
        .await
        .unwrap()
        .unwrap();
    let status = history
        .offers
        .iter()
        .find(|offer| offer.store == "KaBuM!")
        .unwrap()
        .status;
    assert_eq!(status.status, OfferStatus::PendingValidation);
    assert_eq!(status.reason, Some(StatusReason::StoreRecovering));

    // Validadas todas, a próxima tentativa bem-sucedida devolve a loja a ativa.
    let id = start_attempt(&pool, kabum).await.unwrap();
    let ids: Vec<(i64, i64, Option<bool>)> = sqlx::query_as(
        "SELECT id, price_cents, in_stock FROM offers WHERE store_id = $1 AND id <> $2",
    )
    .bind(kabum)
    .bind(offer)
    .fetch_all(&pool)
    .await
    .unwrap();
    let now = db_now(&pool).await;
    for (other, price, in_stock) in ids {
        let observation = Observation {
            price_cents: u64::try_from(price).unwrap(),
            currency: Currency::Brl,
            in_stock,
            observed_at: now,
        };
        record_observation(&pool, other, &observation, Some(id))
            .await
            .unwrap();
    }
    let state = finish_attempt(
        &pool,
        id,
        AttemptOutcome::Success,
        &AttemptReport::default(),
    )
    .await
    .unwrap();
    assert_eq!(state.status, StoreStatus::Active);
    assert_eq!(state.revalidation_cutoff, None);
    assert_eq!(
        kabum_offers(&load_published(&pool).await.unwrap().catalog),
        26
    );

    // Uma tentativa só se encerra uma vez.
    let error = finish_attempt(
        &pool,
        id,
        AttemptOutcome::Failure,
        &AttemptReport::default(),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("encerrada"), "{error}");
    let linked: i64 = sqlx::query_scalar("SELECT count(*) FROM store_attempts WHERE store_id = $1")
        .bind(kabum)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(linked, 6);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn concurrent_copies_of_one_observation_are_applied_once(pool: PgPool) {
    import_catalog(&pool, &real_catalog()).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;
    let observation = Observation {
        price_cents: 66_999,
        currency: Currency::Brl,
        in_stock: Some(true),
        observed_at: micros("2026-11-01T20:00:00Z"),
    };
    let (left, right) = tokio::join!(
        record_observation(&pool, offer, &observation, None),
        record_observation(&pool, offer, &observation, None),
    );
    let mut kinds = [left.unwrap(), right.unwrap()];
    kinds.sort_by_key(|kind| format!("{kind:?}"));
    assert_eq!(kinds, [ObservationKind::Changed, ObservationKind::Repeated]);
    assert_eq!(events(&pool, offer).await.len(), 1);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_withdrawn_offer_keeps_its_history_and_component(pool: PgPool) {
    import_catalog(&pool, &real_catalog()).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;
    assert!(withdraw_offer(&pool, offer).await.unwrap());
    assert!(!withdraw_offer(&pool, offer).await.unwrap());
    let published = load_published(&pool).await.unwrap();
    assert_eq!(published_price(&published.catalog, FIRST), None);
    let history = load_component_history(&pool, FIRST).await.unwrap().unwrap();
    assert_eq!(history.offers[0].status.status, OfferStatus::Removed);
    assert_eq!(history.offers[0].history.points.len(), 1);

    // Um componente descontinuado continua com histórico consultável (RF-22).
    let catalog = real_catalog();
    let smaller = Catalog::new(CatalogParts {
        components: catalog
            .components
            .iter()
            .filter(|component| component.id != FIRST)
            .cloned()
            .collect(),
        prices: catalog
            .prices
            .iter()
            .filter(|price| price.component_id != FIRST)
            .cloned()
            .collect(),
        format_version: catalog.format_version,
        updated_at: catalog.updated_at.clone(),
        ..CatalogParts::default()
    })
    .unwrap();
    import_catalog(&pool, &smaller).await.unwrap();
    let published = load_published(&pool).await.unwrap();
    assert_eq!(
        published.components.get(FIRST),
        Some(&ComponentStatus::Discontinued)
    );
    let history = load_component_history(&pool, FIRST).await.unwrap().unwrap();
    assert_eq!(history.status, ComponentStatus::Discontinued);
    assert_eq!(history.offers.len(), 1);
    assert!(
        load_component_history(&pool, "nao-existe")
            .await
            .unwrap()
            .is_none()
    );
}

// ---- Proteções do esquema

#[sqlx::test(migrator = "MIGRATOR")]
async fn history_is_append_only_and_currency_is_fixed(pool: PgPool) {
    import_catalog(&pool, &real_catalog()).await.unwrap();
    let offer = offer_id(&pool, FIRST).await;
    import_catalog(
        &pool,
        &observed(&real_catalog(), 66_999, Some(true), "2026-11-01T15:00:00Z"),
    )
    .await
    .unwrap();
    let constraint = |error: sqlx::Error| {
        error
            .as_database_error()
            .and_then(|error| error.constraint())
            .unwrap_or("nenhuma")
            .to_owned()
    };
    for statement in [
        "UPDATE offer_events SET price_cents = 1",
        "DELETE FROM offer_events",
        "TRUNCATE offer_events",
        "DELETE FROM price_points",
        "TRUNCATE price_points CASCADE",
        "UPDATE price_points SET first_price_cents = 1",
        "UPDATE price_points SET last_at = first_at - interval '1 day'",
    ] {
        let error = sqlx::query(statement).execute(&pool).await.unwrap_err();
        assert_eq!(constraint(error), "history_append_only", "{statement}");
    }
    let error = sqlx::query("UPDATE offers SET currency = 'USD' WHERE id = $1")
        .bind(offer)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(constraint(error), "offers_currency_fixed");
    // O último preço do dia pode avançar.
    sqlx::query("UPDATE price_points SET last_at = last_at + interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_suspect_record_is_all_or_nothing(pool: PgPool) {
    import_catalog(&pool, &real_catalog()).await.unwrap();
    let error = sqlx::query("UPDATE offers SET suspect_price_cents = 1 WHERE component_id = $1")
        .bind(FIRST)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("offers_suspect_complete")
    );
    let error = sqlx::query("UPDATE offers SET removed_at = now() WHERE component_id = $1")
        .bind(FIRST)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("offers_position_when_listed")
    );
}

// ---- Migrações seguras

const FIRST_MIGRATION: i64 = 20_261_102_120_000;

#[test]
fn applied_migrations_never_change() {
    // Uma migração aplicada é imutável: mudar o arquivo quebraria todo banco que já a aplicou. Para mudar
    // o esquema, crie outra migração.
    let pinned = [
        (
            FIRST_MIGRATION,
            "8ca8ddc688bfc9ed5b25d23ee705c77bf5d7439ccdc5900984a0767c8c9e78e20284050f62b8e85c90283fded21343f1",
        ),
        (
            20_261_102_200_000,
            "c78ccf80ffaa3170a715f1e4677d346d3fef8af74205f3b252dba2a5b1824eee02832623a890b88bb41b2900116ce9fc",
        ),
        (
            20_261_103_120_000,
            "46ec50ca9c75c2c856ed094a58f009d6cf368b56949b8dd257b39739f47fae94c646e730cd6cc110a0c604c854f69974",
        ),
    ];
    let current: Vec<(i64, String)> = MIGRATOR
        .iter()
        .map(|migration| {
            (
                migration.version,
                migration
                    .checksum
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect(),
            )
        })
        .collect();
    for (version, checksum) in pinned {
        assert!(
            current.iter().any(|(v, c)| *v == version && c == checksum),
            "a migração {version} mudou"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn the_upgrade_keeps_the_data_of_the_first_schema(pool: PgPool) {
    MIGRATOR.run_to(FIRST_MIGRATION, &pool).await.unwrap();
    assert!(matches!(
        check_schema(&pool).await.unwrap(),
        SchemaStatus::Behind { .. }
    ));
    // Dados como a versão de M2 os gravava.
    sqlx::raw_sql(
        "INSERT INTO catalog_info (format_version, updated_at) VALUES (1, '2026-11-01T13:52:45Z');
         INSERT INTO components (id, catalog_position, component_type, name, platform)
             VALUES ('cpu-a', 0, 'cpu', 'CPU', 'unknown');
         INSERT INTO stores (name) VALUES ('Loja');
         INSERT INTO offers (catalog_position, component_id, store_id, price_cents, currency, url,
                             in_stock, observed_at, origin, source)
             SELECT 0, 'cpu-a', id, 69999, 'BRL', 'https://loja.example/a', true,
                    '2026-11-01T13:45:17Z', 'manual', 'página' FROM stores;
         INSERT INTO offer_events (offer_id, kind, price_cents, occurred_at)
             SELECT id, 'price_changed', 69999, '2026-11-01T13:45:17Z' FROM offers;",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate(&pool).await.unwrap();
    assert_eq!(check_schema(&pool).await.unwrap(), SchemaStatus::Current);
    let (checked, verified, removed): (
        time::OffsetDateTime,
        time::OffsetDateTime,
        Option<time::OffsetDateTime>,
    ) = sqlx::query_as("SELECT last_checked_at, observed_at, removed_at FROM offers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((checked, removed), (verified, None));
    assert_eq!(events_count(&pool).await, 1);
    let published = load_published(&pool).await.unwrap();
    assert_eq!(published_price(&published.catalog, "cpu-a"), Some(69_999));
    assert_eq!(published.revision, 1);
    // Rodar de novo não muda nada.
    migrate(&pool).await.unwrap();
    assert_eq!(load_published(&pool).await.unwrap().revision, 1);
}

async fn events_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM offer_events")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_schema_check_refuses_a_tampered_or_unknown_history(pool: PgPool) {
    assert_eq!(check_schema(&pool).await.unwrap(), SchemaStatus::Current);

    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
                 VALUES (20991231000000, 'futura', true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        check_schema(&pool).await.unwrap(),
        SchemaStatus::Ahead {
            unknown: vec![20_991_231_000_000]
        }
    );
    assert!(check_schema(&pool).await.unwrap().is_usable());

    sqlx::query("UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = $1")
        .bind(FIRST_MIGRATION)
        .execute(&pool)
        .await
        .unwrap();
    let status = check_schema(&pool).await.unwrap();
    assert_eq!(
        status,
        SchemaStatus::Mismatch {
            versions: vec![FIRST_MIGRATION]
        }
    );
    assert!(!status.is_usable());
}

#[sqlx::test(migrations = false)]
async fn an_empty_database_is_behind_and_has_no_catalog(pool: PgPool) {
    assert!(matches!(
        check_schema(&pool).await.unwrap(),
        SchemaStatus::Behind { pending } if pending.len() == MIGRATOR.iter().count()
    ));
    migrate(&pool).await.unwrap();
    let published = load_published(&pool).await.unwrap();
    assert_eq!(published.revision, 0);
    assert!(published.catalog.components.is_empty());
    let error = export_catalog(&pool).await.unwrap_err();
    assert!(error.to_string().contains("import-catalog"), "{error}");
}
