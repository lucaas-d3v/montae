//! Política de frescor de preço: `fresh` até 30 dias, `aging` de 31 a 90 e `stale` acima de 90.
//!
//! `aging` ainda pode ser recomendado, mas a resposta expõe o estado e a data mais antiga; `stale`
//! continua indo para `review_candidates`.

mod common;

use common::{RECOMMEND, Standard, get, make_component, make_price, post_json};
use montador_backend::api::build_app;
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::domain::enums::{
    ComponentType, Currency, PriceFreshness, RecommendationStatus,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use montador_backend::mounting::generator::{DEFAULT_MAX_COMBOS, generate_at};
use serde_json::json;

const DAY: i64 = 86_400_000_000;
/// Observação dos preços sintéticos de `common::make_price`.
const OBSERVED: &str = "2024-01-01T00:00:00Z";

fn observed() -> i64 {
    parse_utc_micros(OBSERVED).unwrap()
}

fn windows(fresh: u32, max: u32) -> CatalogParts {
    CatalogParts {
        fresh_price_days: fresh,
        max_price_age_days: max,
        ..CatalogParts::default()
    }
}

fn single_price_catalog() -> Catalog {
    Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![make_price("cpu1", 100)],
        ..CatalogParts::default()
    })
    .unwrap()
}

#[test]
fn default_windows_are_30_and_90_days() {
    let catalog = single_price_catalog();
    assert_eq!(catalog.fresh_price_days, 30);
    assert_eq!(catalog.max_price_age_days, 90);
}

#[test]
fn freshness_bands_have_exact_boundaries_at_30_31_90_and_91_days() {
    let catalog = single_price_catalog();
    let price = catalog.price_for("cpu1", Currency::Brl).unwrap();
    let at = |offset: i64| catalog.price_freshness(price, observed() + offset);

    assert_eq!(at(0), Some(PriceFreshness::Fresh));
    assert_eq!(at(30 * DAY), Some(PriceFreshness::Fresh));
    assert_eq!(at(30 * DAY + 1), Some(PriceFreshness::Aging));
    assert_eq!(at(31 * DAY), Some(PriceFreshness::Aging));
    assert_eq!(at(90 * DAY), Some(PriceFreshness::Aging));
    assert_eq!(at(90 * DAY + 1), Some(PriceFreshness::Stale));
    assert_eq!(at(91 * DAY), Some(PriceFreshness::Stale));

    assert!(!catalog.is_price_stale(price, observed() + 90 * DAY));
    assert!(catalog.is_price_stale(price, observed() + 91 * DAY));
}

#[test]
fn unparseable_observation_has_no_freshness_and_is_not_stale() {
    let catalog = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![PriceRecord::new(
            "cpu1",
            "loja",
            1,
            Currency::Brl,
            "ontem",
            "teste",
        )],
        ..CatalogParts::default()
    })
    .unwrap();
    let price = catalog.price_for("cpu1", Currency::Brl).unwrap();
    assert_eq!(catalog.price_freshness(price, i64::MAX / 2), None);
    assert!(!catalog.is_price_stale(price, i64::MAX / 2));
}

#[test]
fn fresh_window_longer_than_stale_window_is_rejected() {
    let error = Catalog::new(windows(91, 90)).unwrap_err();
    assert!(error.contains("fresh_price_days"), "{error}");
    assert!(Catalog::new(windows(90, 90)).is_ok());
    assert!(Catalog::new(windows(0, 0)).is_ok());
}

#[test]
fn custom_windows_move_the_boundaries() {
    let catalog = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![make_price("cpu1", 100)],
        ..windows(7, 14)
    })
    .unwrap();
    let price = catalog.price_for("cpu1", Currency::Brl).unwrap();
    assert_eq!(
        catalog.price_freshness(price, observed() + 7 * DAY),
        Some(PriceFreshness::Fresh)
    );
    assert_eq!(
        catalog.price_freshness(price, observed() + 8 * DAY),
        Some(PriceFreshness::Aging)
    );
    assert_eq!(
        catalog.price_freshness(price, observed() + 15 * DAY),
        Some(PriceFreshness::Stale)
    );
}

fn standard_with_default_windows() -> Catalog {
    let (components, prices) = Standard::default().parts();
    Catalog::new(CatalogParts {
        components,
        prices,
        ..CatalogParts::default()
    })
    .unwrap()
}

#[test]
fn fresh_config_reports_fresh_and_no_aging_ids() {
    let catalog = standard_with_default_windows();
    let result = generate_at(
        &catalog,
        &MountRequest::new(300_000),
        DEFAULT_MAX_COMBOS,
        observed() + 30 * DAY,
    )
    .unwrap();
    let config = &result.configs[0];
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
    assert_eq!(config.price_freshness, Some(PriceFreshness::Fresh));
    assert!(config.aging_price_component_ids.is_empty());
    assert!(config.stale_price_component_ids.is_empty());
    assert_eq!(config.oldest_price_observed_at, Some(OBSERVED));
}

#[test]
fn aging_config_is_still_recommended_and_exposes_aging_ids() {
    let catalog = standard_with_default_windows();
    for offset in [31 * DAY, 90 * DAY] {
        let result = generate_at(
            &catalog,
            &MountRequest::new(300_000),
            DEFAULT_MAX_COMBOS,
            observed() + offset,
        )
        .unwrap();
        let config = &result.configs[0];
        assert_eq!(
            config.recommendation_status,
            RecommendationStatus::Recommended
        );
        assert_eq!(config.price_freshness, Some(PriceFreshness::Aging));
        assert_eq!(config.aging_price_component_ids.len(), 7);
        assert!(config.stale_price_component_ids.is_empty());
        assert_eq!(config.oldest_price_observed_at, Some(OBSERVED));
    }
}

#[test]
fn stale_config_goes_to_review_after_90_days() {
    let catalog = standard_with_default_windows();
    let result = generate_at(
        &catalog,
        &MountRequest::new(300_000),
        DEFAULT_MAX_COMBOS,
        observed() + 91 * DAY,
    )
    .unwrap();
    let config = &result.configs[0];
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    assert_eq!(config.price_freshness, Some(PriceFreshness::Stale));
    assert_eq!(config.stale_price_component_ids.len(), 7);
    assert!(config.aging_price_component_ids.is_empty());
}

#[test]
fn worst_state_wins_when_one_price_is_older() {
    let (components, mut prices) = Standard::default().parts();
    let old = prices
        .iter()
        .position(|p| p.component_id == "psu1")
        .unwrap();
    prices[old] = PriceRecord::new(
        "psu1",
        "loja-teste",
        prices[old].price_cents,
        Currency::Brl,
        "2023-11-01T00:00:00Z",
        "teste",
    );
    let catalog = Catalog::new(CatalogParts {
        components,
        prices,
        ..CatalogParts::default()
    })
    .unwrap();
    let result = generate_at(
        &catalog,
        &MountRequest::new(300_000),
        DEFAULT_MAX_COMBOS,
        observed() + 10 * DAY,
    )
    .unwrap();
    let config = &result.configs[0];
    assert_eq!(config.price_freshness, Some(PriceFreshness::Aging));
    assert_eq!(config.aging_price_component_ids, ["psu1"]);
    assert_eq!(
        config.oldest_price_observed_at,
        Some("2023-11-01T00:00:00Z")
    );
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
}

/// Janela larga o bastante para os preços de 2024 serem `aging` contra o relógio real.
fn aging_app() -> axum::Router {
    let (components, prices) = Standard::default().parts();
    build_app(
        Catalog::new(CatalogParts {
            components,
            prices,
            ..windows(30, 36_500)
        })
        .unwrap(),
    )
}

#[tokio::test]
async fn recommend_response_exposes_freshness_and_the_store_notice() {
    let body = post_json(
        &aging_app(),
        RECOMMEND,
        json!({"budget_cents": 300_000, "currency": "BRL"}),
    )
    .await
    .json();
    let config = &body["configs"][0];
    assert_eq!(config["recommendation_status"], "recommended");
    assert_eq!(config["price_freshness"], "aging");
    assert_eq!(config["oldest_price_observed_at"], OBSERVED);
    assert_eq!(
        config["price_notice"],
        "Preço visto em 31/12/2023 — confira na loja."
    );
    assert_eq!(
        config["aging_price_component_ids"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(config["stale_price_component_ids"], json!([]));
}

#[tokio::test]
async fn fresh_configs_have_no_store_notice() {
    let body = post_json(
        &build_app(common::make_catalog(
            Standard::default().parts().0,
            Standard::default().parts().1,
        )),
        RECOMMEND,
        json!({"budget_cents": 300_000, "currency": "BRL"}),
    )
    .await
    .json();
    let config = &body["configs"][0];
    assert_eq!(config["price_freshness"], "fresh");
    assert!(config["price_notice"].is_null());
    assert_eq!(config["aging_price_component_ids"], json!([]));
}

#[tokio::test]
async fn catalog_exposes_freshness_per_price_and_the_windows() {
    let body = get(&aging_app(), "/api/v1/catalog/components").await.json();
    assert_eq!(body["catalog"]["fresh_price_days"], 30);
    assert_eq!(body["catalog"]["max_price_age_days"], 36_500);
    let cpu = body["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "cpu1")
        .unwrap();
    assert_eq!(cpu["price_freshness"], "aging");
    assert_eq!(cpu["prices"][0]["freshness"], "aging");
}

#[test]
fn notice_date_uses_brasilia_time() {
    use montador_backend::api::recommend::format_date_br;
    let at = |text: &str| format_date_br(parse_utc_micros(text).unwrap());
    assert_eq!(at("2026-10-25T16:47:22Z"), "25/10/2026");
    assert_eq!(at("2026-10-26T02:59:59Z"), "25/10/2026");
    assert_eq!(at("2026-10-26T03:00:00Z"), "26/10/2026");
    assert_eq!(at("2024-02-29T12:00:00-03:00"), "29/02/2024");
    assert_eq!(at("2000-03-01T03:00:00Z"), "01/03/2000");
}
