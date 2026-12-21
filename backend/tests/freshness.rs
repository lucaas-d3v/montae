//! Validade dos preços: 7 dias `fresh`, 8 a 30 dias `aging` (recomendável com aviso), >30 `stale`.

mod common;

use axum::http::StatusCode;
use common::{RECOMMEND, Standard, get, post_json};
use montador_backend::api::build_app_with_clock;
use montador_backend::api::cors::AllowedOrigins;
use montador_backend::api::limits::SearchLimiter;
use montador_backend::api::recommend::format_day_month_br;
use montador_backend::catalog::{Catalog, CatalogParts, MICROS_PER_DAY};
use montador_backend::clock::Clock;
use montador_backend::domain::enums::PriceFreshness;
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use serde_json::json;

const OBSERVED: &str = "2026-12-20T15:00:00Z";

fn observed() -> i64 {
    parse_utc_micros(OBSERVED).unwrap()
}

fn catalog_at(observed_at: &str) -> Catalog {
    let (components, prices) = Standard::default().parts();
    let prices = prices
        .into_iter()
        .map(|price| {
            let mut next = PriceRecord::new(
                price.component_id,
                price.store,
                price.price_cents,
                price.currency,
                observed_at,
                price.source,
            );
            next.in_stock = price.in_stock;
            next
        })
        .collect();
    Catalog::new(CatalogParts {
        components,
        prices,
        ..CatalogParts::default()
    })
    .unwrap()
}

fn app_at(catalog: Catalog, now_utc_micros: i64) -> axum::Router {
    build_app_with_clock(
        catalog,
        AllowedOrigins::default(),
        SearchLimiter::default(),
        Clock::Fixed(now_utc_micros),
    )
}

#[test]
fn freshness_boundaries_are_exact_at_7_and_30_days() {
    let catalog = catalog_at(OBSERVED);
    let price = &catalog.prices[0];
    let obs = observed();

    assert_eq!(
        catalog.price_freshness(price, obs),
        Some(PriceFreshness::Fresh)
    );
    assert_eq!(
        catalog.price_freshness(price, obs + 7 * MICROS_PER_DAY),
        Some(PriceFreshness::Fresh)
    );
    assert_eq!(
        catalog.price_freshness(price, obs + 7 * MICROS_PER_DAY + 1),
        Some(PriceFreshness::Aging)
    );
    assert_eq!(
        catalog.price_freshness(price, obs + 8 * MICROS_PER_DAY),
        Some(PriceFreshness::Aging)
    );
    assert_eq!(
        catalog.price_freshness(price, obs + 30 * MICROS_PER_DAY),
        Some(PriceFreshness::Aging)
    );
    assert_eq!(
        catalog.price_freshness(price, obs + 30 * MICROS_PER_DAY + 1),
        Some(PriceFreshness::Stale)
    );
    assert_eq!(
        catalog.price_freshness(price, obs + 31 * MICROS_PER_DAY),
        Some(PriceFreshness::Stale)
    );
    assert_eq!(
        catalog.price_freshness(price, obs - 1),
        Some(PriceFreshness::Stale)
    );
    assert!(catalog.is_price_stale(price, obs - 1));
    assert!(!catalog.is_price_stale(price, obs + 30 * MICROS_PER_DAY));
}

#[test]
fn custom_windows_are_validated_and_applied() {
    let catalog = catalog_at(OBSERVED);
    let err = catalog.with_price_windows(15, 10).unwrap_err();
    assert!(err.contains("fresh_price_days"));

    let custom = catalog_at(OBSERVED).with_price_windows(3, 10).unwrap();
    let price = &custom.prices[0];
    let obs = observed();
    assert_eq!(
        custom.price_freshness(price, obs + 3 * MICROS_PER_DAY),
        Some(PriceFreshness::Fresh)
    );
    assert_eq!(
        custom.price_freshness(price, obs + 3 * MICROS_PER_DAY + 1),
        Some(PriceFreshness::Aging)
    );
    assert_eq!(
        custom.price_freshness(price, obs + 10 * MICROS_PER_DAY + 1),
        Some(PriceFreshness::Stale)
    );
}

#[test]
fn day_month_uses_brasilia_timezone() {
    // 2026-12-21T02:59:59Z ainda é 20/12 em Brasília (UTC-3).
    assert_eq!(
        format_day_month_br(parse_utc_micros("2026-12-21T02:59:59Z").unwrap()),
        "20/12"
    );
    // 2026-12-21T03:00:00Z já é 21/12 em Brasília.
    assert_eq!(
        format_day_month_br(parse_utc_micros("2026-12-21T03:00:00Z").unwrap()),
        "21/12"
    );
}

#[tokio::test]
async fn aging_prices_remain_recommended_with_the_exact_notice() {
    let obs = parse_utc_micros("2026-12-21T01:00:00Z").unwrap(); // 20/12 em Brasília
    let app = app_at(catalog_at("2026-12-21T01:00:00Z"), obs + 8 * MICROS_PER_DAY);

    let health = get(&app, "/health").await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!(health.json()["status"], "ok");
    assert_eq!(health.json()["prices"]["state"], "aging");
    assert_eq!(health.json()["prices"]["fresh_days"], 7);
    assert_eq!(health.json()["prices"]["max_age_days"], 30);

    let catalog = get(&app, "/api/v1/catalog/components").await.json();
    assert_eq!(catalog["catalog"]["fresh_price_days"], 7);
    assert_eq!(catalog["catalog"]["max_price_age_days"], 30);
    assert_eq!(catalog["components"][0]["price_freshness"], "aging");
    assert_eq!(catalog["components"][0]["prices"][0]["freshness"], "aging");

    let rec = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000}))
        .await
        .json();
    assert_eq!(rec["configs"].as_array().unwrap().len(), 1);
    let config = &rec["configs"][0];
    assert_eq!(config["recommendation_status"], "recommended");
    assert_eq!(config["price_freshness"], "aging");
    assert_eq!(
        config["price_notice"],
        "Preço visto em 20/12, confira na loja"
    );
    assert!(
        !config["aging_price_component_ids"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn stale_prices_after_30_days_move_build_to_review() {
    let app = app_at(catalog_at(OBSERVED), observed() + 30 * MICROS_PER_DAY + 1);
    let rec = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000}))
        .await
        .json();
    assert_eq!(rec["configs"], json!([]));
    let candidate = &rec["review_candidates"][0];
    assert_eq!(candidate["price_freshness"], "stale");
    assert!(candidate["price_notice"].is_null());
    assert!(
        !candidate["stale_price_component_ids"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn fresh_prices_within_7_days_have_no_notice() {
    let app = app_at(catalog_at(OBSERVED), observed() + 7 * MICROS_PER_DAY);
    let rec = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000}))
        .await
        .json();
    let config = &rec["configs"][0];
    assert_eq!(config["price_freshness"], "fresh");
    assert!(config["price_notice"].is_null());
    assert_eq!(config["aging_price_component_ids"], json!([]));
}
