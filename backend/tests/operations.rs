//! Continuidade operacional: saúde, idade dos preços, disponibilidade e limite de buscas simultâneas.

mod common;

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Router;
use axum::http::{StatusCode, header};
use common::{RECOMMEND, Reply, Standard, get, make_catalog, post_json, standard};
use montador_backend::api::cors::AllowedOrigins;
use montador_backend::api::limits::SearchLimiter;
use montador_backend::api::{build_app, build_app_with_clock, build_app_with_limiter};
use montador_backend::catalog::{Catalog, CatalogParts, PriceState};
use montador_backend::clock::Clock;
use montador_backend::domain::enums::RecommendationStatus;
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use montador_backend::mounting::generator::{DEFAULT_MAX_COMBOS, generate_at};
use serde_json::{Value, json};

const DAY_MICROS: i64 = 86_400_000_000;
const OBSERVED: &str = "2026-10-25T00:00:00Z";

fn observed_micros() -> i64 {
    parse_utc_micros(OBSERVED).unwrap()
}

/// Catálogo padrão com todos os preços observados em `OBSERVED` e janela de 30 dias.
fn catalog_with_window() -> Catalog {
    let (components, prices) = Standard::default().parts();
    let prices = prices
        .into_iter()
        .map(|price| {
            let mut renewed = PriceRecord::new(
                price.component_id,
                price.store,
                price.price_cents,
                price.currency,
                OBSERVED,
                price.source,
            );
            renewed.in_stock = price.in_stock;
            renewed
        })
        .collect();
    Catalog::new(CatalogParts {
        components,
        prices,
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .unwrap()
}

/// Catálogo padrão com todos os preços observados em `OBSERVED` e a janela padrão do catálogo.
fn catalog_with_default_window() -> Catalog {
    let window = catalog_with_window();
    Catalog::new(CatalogParts {
        components: window.components.clone(),
        prices: window.prices.clone(),
        ..CatalogParts::default()
    })
    .unwrap()
}

/// Catálogo padrão em que `change` altera o primeiro preço.
fn catalog_with_first_price(change: impl FnOnce(&mut PriceRecord)) -> Catalog {
    let (components, mut prices) = Standard::default().parts();
    change(&mut prices[0]);
    make_catalog(components, prices)
}

async fn recommend(app: &Router) -> Reply {
    post_json(app, RECOMMEND, json!({"budget_cents": 1_000_000})).await
}

// ---- /health

#[tokio::test]
async fn health_is_ok_with_catalog_and_current_prices() {
    let catalog = standard();
    let total = catalog.prices.len();
    let reply = get(&build_app(catalog), "/health").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.json(),
        json!({
            "status": "ok",
            "catalog_state": "loaded",
            "prices": {
                "state": "current",
                "total": total,
                "aging": 0,
                "stale": 0,
                "expiring_soon": 0,
                "unavailable": 0,
                "availability_unknown": 0,
                "fresh_days": 36_500,
                "max_age_days": 36_500,
                "oldest_observed_at": "2024-01-01T00:00:00Z",
            },
        })
    );
}

#[tokio::test]
async fn health_is_unavailable_when_the_catalog_is_missing() {
    let reply = get(&build_app(Catalog::unavailable("ausente")), "/health").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    let body = reply.json();
    assert_eq!(body["status"], "unavailable");
    assert_eq!(body["catalog_state"], "unavailable");
    assert_eq!(body["prices"]["state"], "none");
    assert_eq!(body["prices"]["total"], 0);
}

#[tokio::test]
async fn health_is_unavailable_when_the_catalog_is_empty() {
    let reply = get(&build_app(Catalog::empty(None)), "/health").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.json()["catalog_state"], "empty");
}

#[tokio::test]
async fn health_stays_up_but_degraded_when_prices_expire() {
    // Os preços sintéticos são de 2024: com janela de 30 dias, estão vencidos em qualquer data real.
    let (components, prices) = Standard::default().parts();
    let total = prices.len();
    let catalog = Catalog::new(CatalogParts {
        components,
        prices,
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .unwrap();
    let reply = get(&build_app(catalog), "/health").await;
    // O catálogo continua navegável, então não é motivo para a plataforma reiniciar o serviço.
    assert_eq!(reply.status, StatusCode::OK);
    let body = reply.json();
    assert_eq!(body["status"], "degraded");
    assert_eq!(body["prices"]["state"], "stale");
    assert_eq!(body["prices"]["stale"], total);
}

#[tokio::test]
async fn health_is_degraded_when_the_catalog_has_no_prices() {
    let (components, _) = Standard::default().parts();
    let reply = get(&build_app(make_catalog(components, Vec::new())), "/health").await;
    assert_eq!(reply.status, StatusCode::OK);
    let body = reply.json();
    assert_eq!(body["status"], "degraded");
    assert_eq!(body["prices"]["state"], "none");
    assert!(body["prices"]["oldest_observed_at"].is_null());
}

// ---- Idade dos preços

#[test]
fn price_report_warns_seven_days_before_expiry() {
    let catalog = catalog_with_window();
    let total = catalog.prices.len();
    let at = |days: i64| catalog.price_report(observed_micros() + days * DAY_MICROS);

    let current = at(7);
    assert_eq!(current.state(), PriceState::Current);
    assert_eq!(current.aging, 0);
    assert_eq!(current.expiring_soon, 0);

    let aging = at(8);
    assert_eq!(aging.state(), PriceState::Aging);
    assert_eq!(aging.aging, total);
    assert_eq!(aging.expiring_soon, 0);
    assert_eq!(aging.stale, 0);

    let expiring = at(23);
    assert_eq!(expiring.state(), PriceState::Expiring);
    assert_eq!(expiring.aging, total);
    assert_eq!(expiring.expiring_soon, total);
    assert_eq!(expiring.stale, 0);

    let last_moment = at(30);
    assert_eq!(last_moment.state(), PriceState::Expiring);
    assert_eq!(last_moment.aging, total);
    assert_eq!(last_moment.stale, 0);

    let stale = catalog.price_report(observed_micros() + 30 * DAY_MICROS + 1);
    assert_eq!(stale.state(), PriceState::Stale);
    assert_eq!(stale.aging, 0);
    assert_eq!(stale.stale, total);
    assert_eq!(stale.expiring_soon, 0);
    assert_eq!(stale.oldest_observed_at, Some(OBSERVED));
}

#[test]
fn manual_prices_are_fresh_for_seven_days_and_expire_after_thirty() {
    let catalog = catalog_with_default_window();
    assert_eq!(catalog.fresh_price_days, 7);
    assert_eq!(catalog.max_price_age_days, 30);
    let price = &catalog.prices[0];
    assert!(!catalog.is_price_stale(price, observed_micros() + 7 * DAY_MICROS));
    assert!(!catalog.is_price_stale(price, observed_micros() + 30 * DAY_MICROS));
    assert!(catalog.is_price_stale(price, observed_micros() + 30 * DAY_MICROS + 1));
}

#[test]
fn the_expiry_warning_starts_seven_days_before_the_deadline() {
    let catalog = catalog_with_default_window();
    let at = |micros: i64| catalog.price_report(observed_micros() + micros).state();
    assert_eq!(at(7 * DAY_MICROS), PriceState::Current);
    assert_eq!(at(7 * DAY_MICROS + 1), PriceState::Aging);
    assert_eq!(at(23 * DAY_MICROS - 1), PriceState::Aging);
    assert_eq!(at(23 * DAY_MICROS), PriceState::Expiring);
    assert_eq!(at(30 * DAY_MICROS), PriceState::Expiring);
    assert_eq!(at(30 * DAY_MICROS + 1), PriceState::Stale);
}

#[test]
fn an_offer_older_than_thirty_days_is_never_recommended() {
    let catalog = catalog_with_default_window();
    let request = MountRequest::new(1_000_000);
    let run = |days: i64| {
        generate_at(
            &catalog,
            &request,
            DEFAULT_MAX_COMBOS,
            observed_micros() + days * DAY_MICROS,
        )
        .unwrap()
    };
    let recommended = |result: &montador_backend::mounting::build::GenerationResult<'_>| {
        result
            .configs
            .iter()
            .filter(|config| config.recommendation_status == RecommendationStatus::Recommended)
            .count()
    };
    assert!(recommended(&run(7)) > 0);
    assert!(recommended(&run(30)) > 0);
    let expired = run(31);
    assert_eq!(recommended(&expired), 0);
    assert!(
        expired
            .configs
            .iter()
            .all(|config| !config.stale_price_component_ids.is_empty())
    );
}

#[tokio::test]
async fn health_publishes_the_seven_and_thirty_day_windows() {
    let reply = get(&build_app(catalog_with_default_window()), "/health").await;
    assert_eq!(reply.json()["prices"]["fresh_days"], 7);
    assert_eq!(reply.json()["prices"]["max_age_days"], 30);
}

#[tokio::test]
async fn a_fixed_clock_judges_freshness_at_that_instant() {
    // No relógio do sistema, os preços de OBSERVED já venceram; no relógio fixo, têm um dia.
    let app = build_app_with_clock(
        catalog_with_default_window(),
        AllowedOrigins::default(),
        SearchLimiter::default(),
        Clock::Fixed(observed_micros() + DAY_MICROS),
    );
    let health = get(&app, "/health").await.json();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["prices"]["state"], "current");
    let body = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000}))
        .await
        .json();
    assert_eq!(body["configs"].as_array().unwrap().len(), 1);

    let real = get(&build_app(catalog_with_default_window()), "/health")
        .await
        .json();
    assert_eq!(real["prices"]["state"], "stale");
}

#[test]
fn price_report_counts_offers_without_confirmed_stock() {
    let catalog = catalog_with_first_price(|price| price.in_stock = Some(false));
    assert_eq!(catalog.price_report(observed_micros()).unavailable, 1);
    let catalog = catalog_with_first_price(|price| price.in_stock = None);
    assert_eq!(
        catalog.price_report(observed_micros()).availability_unknown,
        1
    );
}

#[test]
fn a_price_from_the_future_is_never_current() {
    let catalog = catalog_with_window();
    let before_observation = observed_micros() - 1;
    assert!(catalog.is_price_stale(&catalog.prices[0], before_observation));

    let request = MountRequest::new(1_000_000);
    let result = generate_at(&catalog, &request, DEFAULT_MAX_COMBOS, before_observation).unwrap();
    let config = &result.configs[0];
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    assert!(!config.stale_price_component_ids.is_empty());
}

// ---- Disponibilidade

#[test]
fn an_offer_out_of_stock_is_not_recommended() {
    let catalog = catalog_with_first_price(|price| price.in_stock = Some(false));
    let id = catalog.prices[0].component_id.clone();
    let request = MountRequest::new(1_000_000);
    let result = generate_at(&catalog, &request, DEFAULT_MAX_COMBOS, observed_micros()).unwrap();
    let config = &result.configs[0];
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    assert_eq!(config.unavailable_component_ids, [id.as_str()]);
    assert!(config.availability_unknown_component_ids.is_empty());
}

#[test]
fn an_offer_with_unknown_stock_is_not_recommended() {
    let catalog = catalog_with_first_price(|price| price.in_stock = None);
    let id = catalog.prices[0].component_id.clone();
    let request = MountRequest::new(1_000_000);
    let result = generate_at(&catalog, &request, DEFAULT_MAX_COMBOS, observed_micros()).unwrap();
    let config = &result.configs[0];
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    assert_eq!(config.availability_unknown_component_ids, [id.as_str()]);
    assert!(config.unavailable_component_ids.is_empty());
}

#[tokio::test]
async fn recommend_explains_offers_out_of_stock() {
    let catalog = catalog_with_first_price(|price| price.in_stock = Some(false));
    let id = catalog.prices[0].component_id.clone();
    let body = recommend(&build_app(catalog)).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["unavailable_component_ids"], json!([id]));
    assert_eq!(candidate["availability_unknown_component_ids"], json!([]));
    let reasons = candidate["review_reasons"].as_array().unwrap();
    let reason = reasons
        .iter()
        .find(|reason| reason["code"] == "unavailable_offer")
        .expect("motivo de indisponibilidade");
    assert_eq!(reason["component_ids"], json!([id]));
}

#[tokio::test]
async fn recommend_explains_offers_with_unknown_stock() {
    let catalog = catalog_with_first_price(|price| price.in_stock = None);
    let id = catalog.prices[0].component_id.clone();
    let body = recommend(&build_app(catalog)).await.json();
    let candidate = &body["review_candidates"][0];
    let reasons = candidate["review_reasons"].as_array().unwrap();
    let reason = reasons
        .iter()
        .find(|reason| reason["code"] == "availability_unknown")
        .expect("motivo de disponibilidade desconhecida");
    assert_eq!(reason["component_ids"], json!([id]));
}

#[tokio::test]
async fn recommend_keeps_available_offers_recommended() {
    let body = recommend(&build_app(standard())).await.json();
    let config = &body["configs"][0];
    assert_eq!(config["recommendation_status"], "recommended");
    assert_eq!(config["unavailable_component_ids"], json!([]));
    assert_eq!(config["availability_unknown_component_ids"], json!([]));
}

// ---- Limite de buscas simultâneas

fn limited_app(limiter: &SearchLimiter) -> Router {
    build_app_with_limiter(standard(), AllowedOrigins::default(), limiter.clone())
}

#[tokio::test]
async fn recommend_answers_503_while_every_search_slot_is_busy() {
    let limiter = SearchLimiter::new(1, 0, Duration::ZERO);
    let app = limited_app(&limiter);
    let held = limiter.acquire().await.unwrap();

    let busy = recommend(&app).await;
    assert_eq!(busy.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(busy.headers[header::RETRY_AFTER], "5");
    let body: Value = busy.json();
    assert_eq!(body["error_code"], "SERVICE_BUSY");
    assert!(body["message"].is_string());

    // O limite vale só para a busca: catálogo e saúde continuam respondendo.
    assert_eq!(get(&app, "/health").await.status, StatusCode::OK);
    assert_eq!(
        get(&app, "/api/v1/catalog/components").await.status,
        StatusCode::OK
    );

    drop(held);
    assert_eq!(recommend(&app).await.status, StatusCode::OK);
}

#[tokio::test]
async fn an_invalid_request_does_not_wait_for_a_search_slot() {
    let limiter = SearchLimiter::new(1, 0, Duration::ZERO);
    let app = limited_app(&limiter);
    let _held = limiter.acquire().await.unwrap();
    let invalid = post_json(&app, RECOMMEND, json!({"budget_cents": -1})).await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_waiting_request_runs_when_a_slot_is_released() {
    let limiter = SearchLimiter::new(1, 1, Duration::from_secs(30));
    let app = limited_app(&limiter);
    let held = limiter.acquire().await.unwrap();
    let waiting = tokio::spawn(async move { recommend(&app).await });
    tokio::task::yield_now().await;
    drop(held);
    assert_eq!(waiting.await.unwrap().status, StatusCode::OK);
}

#[tokio::test]
async fn a_search_slot_stays_taken_until_the_search_ends() {
    let limiter = SearchLimiter::new(1, 0, Duration::ZERO);
    let app = limited_app(&limiter);
    assert_eq!(recommend(&app).await.status, StatusCode::OK);
    // Terminada a busca, a vaga volta a estar livre.
    assert!(limiter.acquire().await.is_some());
}

#[tokio::test]
async fn the_waiting_line_is_bounded() {
    let limiter = SearchLimiter::new(1, 1, Duration::from_secs(30));
    let _running = limiter.acquire().await.unwrap();
    let in_line = limiter.clone();
    let waiting = tokio::spawn(async move { in_line.acquire().await.is_some() });
    tokio::task::yield_now().await;
    assert!(limiter.acquire().await.is_none());
    waiting.abort();
}

#[tokio::test]
async fn waiting_gives_up_after_the_deadline() {
    let limiter = SearchLimiter::new(1, 1, Duration::from_millis(10));
    let _running = limiter.acquire().await.unwrap();
    assert!(limiter.acquire().await.is_none());
}

// ---- check-prices

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempCatalog(PathBuf);

impl TempCatalog {
    fn new(text: &str) -> Self {
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "montador-operations-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("catalog.json");
        std::fs::write(&path, text).unwrap();
        Self(path)
    }
}

impl Drop for TempCatalog {
    fn drop(&mut self) {
        if let Some(parent) = self.0.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

fn catalog_file(in_stock: bool) -> TempCatalog {
    TempCatalog::new(
        &json!({
            "format_version": 1,
            "updated_at": OBSERVED,
            "components": [{"id": "cpu1", "component_type": "cpu", "name": "CPU"}],
            "prices": [{
                "component_id": "cpu1",
                "store": "Loja",
                "price_cents": 100,
                "currency": "BRL",
                "url": "https://loja.example/cpu1",
                "in_stock": in_stock,
                "observed_at": OBSERVED,
                "source": "página do produto",
            }],
        })
        .to_string(),
    )
}

fn check_prices(path: &std::path::Path, at: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_montador-backend"))
        .args(["check-prices", "--at", at])
        .env("MONTADOR_CATALOG_PATH", path)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn check_prices_passes_with_current_prices() {
    let file = catalog_file(true);
    // Cinco dias depois da verificação: dentro da janela recente de sete dias.
    let output = check_prices(&file.0, "2026-10-30T00:00:00Z");
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[test]
fn check_prices_passes_with_aging_prices() {
    let file = catalog_file(true);
    // Dez dias depois da verificação: com aviso, mas fora dos últimos sete dias.
    let output = check_prices(&file.0, "2026-11-04T00:00:00Z");
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(stdout(&output).contains("Com aviso: 1"));
}

#[test]
fn check_prices_warns_with_a_distinct_exit_code_before_expiry() {
    let file = catalog_file(true);
    // Vinte e cinco dias depois da verificação: vence em menos de sete dias.
    let output = check_prices(&file.0, "2026-11-19T00:00:00Z");
    assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    assert!(stdout(&output).contains("cpu1"));
}

#[test]
fn check_prices_fails_and_names_the_expired_offer() {
    let file = catalog_file(true);
    let output = check_prices(&file.0, "2026-12-01T00:00:00Z");
    assert_eq!(output.status.code(), Some(1), "{}", stdout(&output));
    let report = stdout(&output);
    assert!(report.contains("cpu1"));
    assert!(report.contains("Loja"));
}

#[test]
fn check_prices_reports_an_offer_out_of_stock() {
    let file = catalog_file(false);
    let output = check_prices(&file.0, "2026-10-27T00:00:00Z");
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert!(stdout(&output).contains("cpu1"));
}

#[test]
fn check_prices_fails_without_catalog() {
    let file = catalog_file(true);
    let missing = file.0.with_file_name("nao-existe.json");
    let output = check_prices(&missing, "2026-11-01T00:00:00Z");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn check_prices_fails_with_an_invalid_catalog() {
    let file = TempCatalog::new("{ isto não é json");
    let output = check_prices(&file.0, "2026-11-01T00:00:00Z");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn check_prices_rejects_an_invalid_reference_date() {
    let file = catalog_file(true);
    let output = check_prices(&file.0, "ontem");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--at"));
}
