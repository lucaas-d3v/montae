//! Testes com o catálogo versionado em `data/catalog.json` (ativo) e `data/catalog-archive.json`
//! (arquivo, nunca carregado em produção).
//!
//! As asserções que dependem da freshness usam um instante fixo: os testes não mudam de resultado
//! quando os preços do snapshot envelhecem.

mod common;

use axum::http::StatusCode;
use common::{RECOMMEND, get, post_json, without_risky_kits};
use montador_backend::api::build_app;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{
    CatalogState, CompatStatus, ComponentType, CpuSupportStatus, Currency, FinancialStatus,
    OfferOrigin, Platform, PsuAdequacy, RecommendationStatus,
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
        assert!(is_valid_price_id(&price.id));
        assert_eq!(catalog.price_by_id(&price.id), Some(price));
        assert!(price.price_cents > 0);
        // Uma coleta sempre registra o estoque observado: nunca fica desconhecido.
        assert!(price.in_stock.is_some(), "{}", price.component_id);
        assert!(!price.source.is_empty());
        assert!(
            catalog.component_by_id(&price.component_id).is_some()
                || catalog.kits.iter().any(|kit| kit.id == price.component_id)
        );
        // C-02: todo preço diz como foi obtido.
        assert!(price.origin.is_some(), "{}", price.component_id);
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
                .any(|price| price.component_id == component.id)
                || catalog.kits.iter().any(|kit| kit.contains(&component.id)),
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
    assert!(archive.components.len() >= 133);
    // O preço antigo da Amazon saiu em 22/12/2026: nem o arquivo guarda preço dela digitado à mão.
    assert_eq!(archive.prices.len(), 1);
    assert!(
        archive.component_by_id("case-husky-dome-100").is_some(),
        "case-husky-dome-100 deve estar arquivado"
    );
    for price in &archive.prices {
        assert!(is_valid_price_id(&price.id));
        assert_eq!(archive.price_by_id(&price.id), Some(price));
        assert_eq!(price.origin, Some(OfferOrigin::Manual));
    }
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
fn shipped_catalog_has_no_recommendation_at_700_but_generates_review_candidates() {
    let catalog = shipped();
    let result = generate_at(
        &catalog,
        &MountRequest::new(70_000),
        DEFAULT_MAX_COMBOS,
        observed_at(&catalog),
    )
    .unwrap();
    assert!(result.configs.len() > 25_000);
    assert!(result.limit_reached);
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

#[test]
fn shipped_catalog_recommends_real_configs_at_5000() {
    let catalog = without_risky_kits(&shipped());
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
        assert_eq!(config.psu_assessment.method, "psu-v2");
        assert_eq!(config.psu_assessment.code, "psu_wattage_sufficient");
        assert_eq!(config.financial_status, FinancialStatus::WithinBudget);
        assert!(config.missing_price_component_ids.is_empty());
        assert!(config.stale_price_component_ids.is_empty());
        assert!(config.unavailable_component_ids.is_empty());
        assert!(config.availability_unknown_component_ids.is_empty());
        assert!(config.spec_conflict_component_ids.is_empty());
        assert!(config.total.unwrap().amount_cents <= 500_000);
    }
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
    let configs_two = page("?config_page=2&config_page_size=20", 500_000)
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

#[test]
fn shipped_catalog_pix_prices_match_notes() {
    fn parse_pix_note(note: &str) -> Option<u64> {
        let marker = "valor à vista/PIX";
        let rest = note.split_once(marker)?.1;
        let rest = rest.split_once("R$")?.1.trim_start();
        let amount: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .collect();
        // A nota pode terminar logo depois do valor: "R$ 139,99."
        let (reais, cents) = amount.trim_end_matches('.').split_once(',')?;
        let reais: u64 = reais.replace('.', "").parse().ok()?;
        let cents: u64 = cents.parse().ok()?;
        Some(reais * 100 + cents)
    }

    for catalog in [shipped(), archived()] {
        // O preço de dois pentes é calculado: a nota dele não traz o valor no PIX.
        for price in catalog.prices.iter().filter(|p| !p.id.ends_with("-x2")) {
            let from_note = price.note.as_deref().and_then(parse_pix_note);
            assert_eq!(price.pix_price_cents, from_note, "{}", price.id);
        }
    }
}

#[test]
fn shipped_catalog_counts_at_2026_12_21_match_expected_4000_and_5000() {
    let catalog = shipped();
    let now = parse_utc_micros("2026-12-21T12:00:00-03:00").unwrap();
    let rec_count = |budget| {
        generate_at(
            &catalog,
            &MountRequest::new(budget),
            DEFAULT_MAX_COMBOS,
            now,
        )
        .unwrap()
        .configs
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .count()
    };
    // Eram [91, 688] com as 18 ofertas da Amazon. As que entraram no lugar são do dia 22 e não contam aqui.
    assert_eq!([400_000, 500_000].map(rec_count), [44, 304]);
}

#[test]
fn shipped_catalog_recommends_under_2000_at_2026_12_22() {
    let catalog = shipped();
    let now = parse_utc_micros("2026-12-22T19:30:00-03:00").unwrap();
    let rec_count = |budget| {
        generate_at(
            &catalog,
            &MountRequest::new(budget),
            DEFAULT_MAX_COMBOS,
            now,
        )
        .unwrap()
        .configs
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .count()
    };
    // Contagens de 22/12/2026, já sem a Amazon: menos SSDs, placas-mãe e processadores com oferta para trocar entre si.
    let budgets = [80_000, 90_000, 150_000, 200_000, 300_000, 400_000, 500_000];
    assert_eq!(
        budgets.map(rec_count),
        [0, 3, 81, 318, 4_839, 25_041, 36_838]
    );
}

/// Encaixar não basta: toda recomendação tem processador na lista da placa e cooler que cabe.
#[test]
fn shipped_recommendations_only_use_supported_cpus_and_coolers_that_fit() {
    let catalog = without_risky_kits(&shipped());
    let result = generate_at(
        &catalog,
        &MountRequest::new(1_500_000),
        DEFAULT_MAX_COMBOS,
        observed_at(&catalog),
    )
    .unwrap();
    let recommended: Vec<_> = result
        .configs
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .collect();
    assert!(recommended.len() > 3_000);
    let millimeters = |value: Option<&str>| value.unwrap().parse::<u32>().unwrap();
    for config in recommended {
        let support = config.cpu_support.expect("sem dado não há recomendação");
        assert_eq!(support.status, CpuSupportStatus::Supported, "{}", config.id);
        assert_eq!(support.cpu_id, config.cpu.id);
        let height = match config.cooler {
            Some(cooler) => millimeters(cooler.specs.get("height_mm")),
            None => config.cpu.included_cooler.as_ref().unwrap().height_mm,
        };
        assert!(
            height <= millimeters(config.case.specs.get("max_cooler_height_mm")),
            "{}",
            config.id
        );
        // Placa sem medida pode ser recomendada, mas nunca em silêncio.
        if let Some(gpu) = config.gpu {
            match gpu.specs.get("length_mm") {
                Some(length) => {
                    assert!(
                        millimeters(Some(length))
                            <= millimeters(config.case.specs.get("max_gpu_length_mm"))
                    );
                    assert!(config.gpu_length_unverified.is_none());
                }
                None => assert!(config.gpu_length_unverified.is_some(), "{}", config.id),
            }
        }
        // A MSI só cita o 3200G em BIOS beta e a ASUS não o lista: ele só vale na PCYes e na Gigabyte.
        if config.cpu.id == "cpu-amd-ryzen-3-3200g" {
            assert!(
                ["mb-pcyes-b450-pcyb450-rz564", "mb-gigabyte-a520m-k-v2"]
                    .contains(&config.motherboard.id.as_str())
            );
        }
        assert_ne!(config.cpu.socket.as_deref(), Some("LGA2011-3"));
    }
}

/// O limite de combinações não pode ser o que decide: as recomendações vêm da primeira passagem.
#[test]
fn shipped_recommendations_do_not_depend_on_the_search_limit() {
    let catalog = shipped();
    let now = observed_at(&catalog);
    let count = |limit| {
        generate_at(&catalog, &MountRequest::new(1_500_000), limit, now)
            .unwrap()
            .configs
            .iter()
            .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
            .count()
    };
    assert_eq!(count(DEFAULT_MAX_COMBOS), count(400_000));
}
