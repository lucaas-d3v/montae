//! Testes com o catálogo versionado em `data/catalog.json` (ativo) e `data/catalog-archive.json`
//! (arquivo, nunca carregado em produção).
//!
//! As asserções que dependem da freshness usam um instante fixo: os testes não mudam de resultado
//! quando os preços do snapshot envelhecem.

mod common;

use axum::http::StatusCode;
use common::{RECOMMEND, get, post_json};
use montador_backend::api::build_app;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{
    CatalogState, CompatStatus, ComponentType, Currency, FinancialStatus, Platform, PsuAdequacy,
    RecommendationStatus,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::{is_valid_price_id, parse_utc_micros};
use montador_backend::mounting::generator::{DEFAULT_MAX_COMBOS, generate_at};
use serde_json::json;

fn shipped() -> Catalog {
    load_catalog_or_unavailable(&default_catalog_path()).unwrap()
}

fn archived() -> Catalog {
    let path = default_catalog_path().with_file_name("catalog-archive.json");
    load_catalog_or_unavailable(&path).unwrap()
}

fn observed_at(catalog: &Catalog) -> i64 {
    parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap()
}

#[test]
fn shipped_catalog_is_valid_and_references_only_existing_components() {
    let catalog = shipped();
    assert_eq!(catalog.state, CatalogState::Loaded);
    assert_eq!(catalog.format_version, Some(2));
    assert!(catalog.components.len() >= 49);
    assert!(catalog.prices.len() >= 50);
    for price in &catalog.prices {
        assert_eq!(price.currency, Currency::Brl);
        assert!(price.url.as_deref().unwrap().starts_with("https://"));
        // Nenhum link de afiliado é preenchido sem o programa da loja aprovado (docs/AFFILIATES.md).
        assert!(!price.affiliate());
        assert!(is_valid_price_id(&price.id));
        assert_eq!(catalog.price_by_id(&price.id), Some(price));
        assert!(price.price_cents > 0);
        assert!(price.in_stock.is_some());
        assert!(!price.source.is_empty());
        assert!(catalog.component_by_id(&price.component_id).is_some());
    }
    for (component_type, minimum) in [
        (ComponentType::Cpu, 6),
        (ComponentType::Motherboard, 11),
        (ComponentType::Ram, 9),
        (ComponentType::Storage, 8),
        (ComponentType::Psu, 5),
        (ComponentType::Gpu, 4),
        (ComponentType::Cooler, 3),
        (ComponentType::Case, 3),
    ] {
        assert!(catalog.components_of_type(component_type).count() >= minimum);
    }
}

/// Curadoria: o catálogo ativo só tem peças com preço, e CPU e placa-mãe sempre com plataforma
/// conhecida. O resto vive em `catalog-archive.json`.
#[test]
fn shipped_catalog_only_keeps_priced_parts_with_known_platform() {
    let catalog = shipped();
    for component in &catalog.components {
        assert!(
            catalog
                .prices
                .iter()
                .any(|price| price.component_id == component.id),
            "{} não tem preço",
            component.id
        );
        if matches!(
            component.component_type,
            ComponentType::Cpu | ComponentType::Motherboard
        ) {
            assert_ne!(component.platform, Platform::Unknown, "{}", component.id);
        }
    }
}

#[test]
fn archive_uses_the_strict_loader_and_never_overlaps_the_active_catalog() {
    let archive = archived();
    assert_eq!(archive.state, CatalogState::Loaded);
    assert_eq!(archive.format_version, Some(2));
    assert!(archive.components.len() >= 127);
    // Um preço arquivado só fica como histórico: o loader exige que ele aponte para um componente do
    // próprio arquivo.
    assert!(archive.prices.len() <= archive.components.len());
    let active = shipped();
    for component in &archive.components {
        assert!(
            active.component_by_id(&component.id).is_none(),
            "{} está nos dois arquivos",
            component.id
        );
    }
}

#[tokio::test]
async fn catalog_endpoint_uses_the_shipped_catalog() {
    let catalog = shipped();
    let updated_at = catalog.updated_at.clone();
    let body = get(&build_app(catalog), "/api/v1/catalog/components")
        .await
        .json();
    assert!(body["components"].as_array().unwrap().len() >= 49);
    assert_eq!(body["catalog"]["state"], "loaded");
    assert!(body["catalog"]["price_count"].as_u64().unwrap() >= 50);
    assert_eq!(body["catalog"]["format_version"], 2);
    assert_eq!(body["catalog"]["updated_at"], json!(updated_at));
    assert!(body["explanation"].is_null());
    assert!(
        body["components"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| !c["spec_conflicts"].as_array().unwrap().is_empty())
    );
}

#[test]
fn shipped_catalog_has_no_recommendation_at_1000_but_generates_review_candidates() {
    let catalog = shipped();
    let result = generate_at(
        &catalog,
        &MountRequest::new(100_000),
        DEFAULT_MAX_COMBOS,
        observed_at(&catalog),
    )
    .unwrap();
    assert!(result.configs.len() > 200);
    for config in &result.configs {
        assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    }
    for config in result.configs.iter().take(20) {
        assert_eq!(config.psu_adequacy(), PsuAdequacy::AdequateByModel);
        assert!(config.missing_price_component_ids.is_empty());
        assert!(config.stale_price_component_ids.is_empty());
        assert!(config.incomparable_price_component_ids.is_empty());
    }
}

/// Em 2026-12-20, a montagem mais barata com todas as peças em estoque custava R$ 3.513,46.
#[test]
fn shipped_catalog_recommends_real_configs_at_5000() {
    let catalog = shipped();
    let result = generate_at(
        &catalog,
        &MountRequest::new(500_000),
        DEFAULT_MAX_COMBOS,
        observed_at(&catalog),
    )
    .unwrap();
    let recommended: Vec<_> = result
        .configs
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .collect();
    assert!(!recommended.is_empty());
    for config in recommended {
        assert_eq!(config.compatibility, CompatStatus::Confirmed);
        assert_eq!(config.psu_adequacy(), PsuAdequacy::AdequateByModel);
        assert_eq!(config.psu_assessment.method, "psu-v1");
        assert_eq!(config.psu_assessment.code, "psu_wattage_sufficient");
        assert_eq!(config.financial_status, FinancialStatus::WithinBudget);
        assert!(config.missing_price_component_ids.is_empty());
        assert!(config.stale_price_component_ids.is_empty());
        assert!(config.spec_conflict_component_ids.is_empty());
        assert!(config.out_of_stock_component_ids.is_empty());
        assert!(config.total.unwrap().amount_cents <= 500_000);
    }
}

/// B3: toda CPU do catálogo chega ao resultado, mesmo com o limite de combinações atingido, e as
/// recomendadas são as mesmas da busca sem limite.
#[test]
fn shipped_catalog_considers_every_cpu_and_recommends_as_without_limit() {
    let catalog = shipped();
    let now = observed_at(&catalog);
    let request = MountRequest::new(1_000_000);
    let capped = generate_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).unwrap();
    let cpus: std::collections::BTreeSet<&str> = capped
        .configs
        .iter()
        .map(|config| config.cpu.id.as_str())
        .collect();
    assert_eq!(
        cpus.len(),
        catalog.components_of_type(ComponentType::Cpu).count()
    );
    let unlimited = generate_at(&catalog, &request, 0, now).unwrap();
    assert!(capped.limit_reached);
    assert!(!unlimited.limit_reached);
    let recommended = |result: &montador_backend::mounting::build::GenerationResult<'_>| {
        result
            .configs
            .iter()
            .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
            .map(|c| c.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(recommended(&capped), recommended(&unlimited));
    assert!(!recommended(&capped).is_empty());
}

#[tokio::test]
async fn real_catalog_reports_the_search_limit_in_the_200_response() {
    let app = build_app(shipped());
    let body = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 1_000_000, "currency": "BRL"}),
    )
    .await
    .json();
    assert_eq!(body["limit_reached"], true);
    assert_eq!(body["generated_total"], DEFAULT_MAX_COMBOS);
    let total = |pagination: &str| body[pagination]["total"].as_u64().unwrap();
    assert_eq!(
        total("configs_pagination") + total("review_candidates_pagination"),
        DEFAULT_MAX_COMBOS
    );
}

#[tokio::test]
async fn real_catalog_review_pagination_is_independent_and_bounded() {
    let app = build_app(shipped());
    let page = |query: &'static str, budget: u64| {
        let app = app.clone();
        async move {
            post_json(
                &app,
                &format!("{RECOMMEND}{query}"),
                json!({"budget_cents": budget, "currency": "BRL"}),
            )
            .await
        }
    };
    let first = page("?review_page=1&review_page_size=100", 100_000)
        .await
        .json();
    let second = page("?review_page=2&review_page_size=100", 100_000)
        .await
        .json();
    let configs_two = page("?config_page=2&config_page_size=20", 300_000)
        .await
        .json();

    assert_eq!(first["review_candidates"].as_array().unwrap().len(), 100);
    assert!(
        first["review_candidates_pagination"]["total"]
            .as_u64()
            .unwrap()
            > 200
    );
    let pagination = &second["review_candidates_pagination"];
    assert_eq!(pagination["page"], 2);
    assert_eq!(pagination["page_size"], 100);
    assert_eq!(pagination["has_next"], true);
    assert_eq!(pagination["next_page"], 3);
    let ids = |body: &serde_json::Value| -> std::collections::HashSet<String> {
        body["review_candidates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(ids(&first).is_disjoint(&ids(&second)));

    assert_eq!(configs_two["configs_pagination"]["page"], 2);
    assert_eq!(configs_two["configs_pagination"]["page_size"], 20);
    assert_eq!(configs_two["review_candidates_pagination"]["page"], 1);

    for query in ["?review_page_size=101", "?config_page_size=101"] {
        let invalid = page(query, 100_000).await;
        assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(invalid.json()["error_code"], "VALIDATION_ERROR");
    }
}

#[test]
fn shipped_catalog_prices_are_fresh_at_observation_time() {
    let catalog = shipped();
    let now = observed_at(&catalog);
    for price in &catalog.prices {
        assert!(!catalog.is_price_stale(price, now));
    }
}

const DAY_MICROS: i64 = 86_400_000_000;

fn recommended_at(catalog: &Catalog, budget: u128, now: i64) -> usize {
    generate_at(catalog, &MountRequest::new(budget), DEFAULT_MAX_COMBOS, now)
        .unwrap()
        .configs
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .count()
}

#[test]
fn shipped_catalog_keeps_recommending_with_aging_prices_until_90_days() {
    let catalog = shipped();
    let newest = catalog
        .prices
        .iter()
        .filter_map(|price| price.observed_utc_micros())
        .max()
        .unwrap();
    let oldest = catalog
        .prices
        .iter()
        .filter_map(|price| price.observed_utc_micros())
        .min()
        .unwrap();
    // Com todos os preços entre 31 e 90 dias, as recomendações continuam, agora como `aging`.
    let aging_now = newest + 31 * DAY_MICROS;
    assert!(oldest + 90 * DAY_MICROS >= aging_now);
    assert!(recommended_at(&catalog, 500_000, aging_now) > 0);
    let result = generate_at(
        &catalog,
        &MountRequest::new(500_000),
        DEFAULT_MAX_COMBOS,
        aging_now,
    )
    .unwrap();
    let first = &result.configs[0];
    assert_eq!(
        first.recommendation_status,
        RecommendationStatus::Recommended
    );
    assert_eq!(
        first.price_freshness,
        Some(montador_backend::domain::enums::PriceFreshness::Aging)
    );
    // Depois de 90 dias do preço mais novo, tudo é `stale` e nada é recomendado.
    assert_eq!(
        recommended_at(&catalog, 500_000, newest + 91 * DAY_MICROS),
        0
    );
}
