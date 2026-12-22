//! Porte de `test_generator.py`, `test_phase4_requirements.py`, `test_ranking.py` e
//! `test_reporting.py`, do antigo backend Python.
//!
//! Sem equivalente por imposição do sistema de tipos: `max_combos` negativo ou booleano,
//! `must_use_existing` como string e ranking de moedas diferentes (uma geração só tem uma moeda).

mod common;

use std::collections::BTreeSet;

use common::{Standard, make_price, make_price_in, standard, with_socket, with_specs};
use montador_backend::api::recommend::no_config_details;
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{
    CompatStatus, ComponentType, Currency, FinancialStatus, Platform, PsuAdequacy,
    RecommendationStatus,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::mounting::build::{GenerationResult, Rejection};
use montador_backend::mounting::generator::{DEFAULT_MAX_COMBOS, generate};
use montador_backend::mounting::ranking::rank_configs;

use ComponentType::{Cpu, Gpu, Motherboard, Storage};

const BUDGET: u128 = 1_000_000;

fn request() -> MountRequest {
    MountRequest::new(BUDGET)
}

fn run<'a>(catalog: &'a Catalog, request: &MountRequest) -> GenerationResult<'a> {
    generate(catalog, request, DEFAULT_MAX_COMBOS).unwrap()
}

fn ids(result: &GenerationResult<'_>) -> Vec<String> {
    result.configs.iter().map(|c| c.id.clone()).collect()
}

fn cents(config_index: usize, result: &GenerationResult<'_>) -> u128 {
    result.configs[config_index].total.unwrap().amount_cents
}

fn set<'a>(values: &[&'a str]) -> BTreeSet<&'a str> {
    values.iter().copied().collect()
}

fn am5_cpu(id: &str, integrated: &str) -> Component {
    Component {
        platform: Platform::AmdAm5,
        ..with_socket(
            id,
            Cpu,
            "AM5",
            &[
                ("power_draw_watts", "120"),
                ("integrated_graphics", integrated),
            ],
        )
    }
}

fn am5_board(id: &str) -> Component {
    Component {
        platform: Platform::AmdAm5,
        ..with_socket(
            id,
            Motherboard,
            "AM5",
            &[
                ("ram_type", "DDR5"),
                ("ram_slots", "4"),
                ("power_draw_watts", "50"),
            ],
        )
    }
}

fn has_rejection(result: &GenerationResult<'_>, reason: &str, detail: &str) -> bool {
    result
        .rejected
        .iter()
        .any(|r: &Rejection| r.reason == reason && r.detail == detail)
}

const ALL_STANDARD_IDS: [&str; 7] = ["cpu1", "mb1", "ram1", "st1", "psu1", "cooler1", "case1"];

#[test]
fn valid_build_has_exact_total_and_confirmed_compatibility() {
    let catalog = standard();
    let result = run(&catalog, &request());

    assert_eq!(result.configs.len(), 1);
    let config = &result.configs[0];
    assert_eq!(config.id, "cpu1|mb1|ram1|st1|cooler1|case1|psu1");
    assert_eq!(config.cpu.id, "cpu1");
    assert_eq!(config.motherboard.id, "mb1");
    assert_eq!(config.ram[0].id, "ram1");
    assert_eq!(config.storage[0].id, "st1");
    assert!(config.gpu.is_none());
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert!(config.compatibility_notes.is_empty());
    let total = config.total.unwrap();
    assert_eq!(total.amount_cents, 280_000);
    assert_eq!(total.currency, Currency::Brl);
    assert_eq!(config.financial_status, FinancialStatus::WithinBudget);
    assert_eq!(config.known_subtotal, total);
    assert!(config.missing_price_component_ids.is_empty());
    assert!(config.stale_price_component_ids.is_empty());
    assert!(config.power_missing_component_ids().is_empty());
    assert_eq!(config.psu_adequacy(), PsuAdequacy::AdequateByModel);
    assert_eq!(config.psu_assessment.method, "psu-v2");
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
    let checks: Vec<_> = config.checks.iter().map(|c| (c.rule, c.status)).collect();
    assert_eq!(
        checks,
        [
            ("cpu_motherboard", CompatStatus::Confirmed),
            ("ram", CompatStatus::Confirmed),
            ("cooler", CompatStatus::Confirmed),
            ("case", CompatStatus::Confirmed),
            ("cooler_case", CompatStatus::Confirmed),
        ]
    );
    assert!(result.rejected.is_empty());
    assert!(!result.limit_reached);
}

#[test]
fn budget_boundary_is_inclusive() {
    let catalog = standard();
    let result = run(&catalog, &MountRequest::new(280_000));
    assert_eq!(
        result.configs[0].financial_status,
        FinancialStatus::WithinBudget
    );
}

#[test]
fn budget_exceeded_is_preserved_as_over_budget_build() {
    let catalog = standard();
    let result = run(&catalog, &MountRequest::new(279_999));
    assert_eq!(result.configs.len(), 1);
    assert_eq!(cents(0, &result), 280_000);
    assert_eq!(
        result.configs[0].financial_status,
        FinancialStatus::OverBudget
    );
    assert!(result.rejected.is_empty());
}

#[test]
fn zero_budget_does_not_disable_the_budget_check() {
    let catalog = standard();
    let result = run(&catalog, &MountRequest::new(0));
    assert_eq!(result.configs.len(), 1);
    assert_eq!(
        result.configs[0].financial_status,
        FinancialStatus::OverBudget
    );
}

#[test]
fn missing_price_makes_total_unknown_not_zero() {
    let catalog = Standard {
        prices: Some(vec![]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert!(config.total.is_none());
    assert_eq!(config.financial_status, FinancialStatus::Indeterminate);
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert_eq!(config.known_subtotal.amount_cents, 0);
    assert_eq!(
        set(&config.missing_price_component_ids),
        set(&ALL_STANDARD_IDS)
    );
}

#[test]
fn partial_prices_make_total_unknown_not_partial_sum() {
    let catalog = Standard {
        prices: Some(vec![
            ("cpu1", 100_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
        ]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert!(config.total.is_none());
    assert_eq!(config.financial_status, FinancialStatus::Indeterminate);
    assert_eq!(config.known_subtotal.amount_cents, 230_000);
    assert_eq!(
        set(&config.missing_price_component_ids),
        set(&["psu1", "cooler1", "case1"])
    );
}

#[test]
fn different_currency_is_not_converted_or_counted_as_zero() {
    let catalog = Standard {
        prices: Some(vec![
            ("cpu1", 100_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
        ]),
        extra_prices: vec![make_price_in("psu1", 25_000, Currency::Usd)],
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert!(config.total.is_none());
    assert_eq!(config.financial_status, FinancialStatus::Indeterminate);
    assert_eq!(config.currency, Currency::Brl);
    assert_eq!(config.known_subtotal.amount_cents, 230_000);
    assert_eq!(
        set(&config.missing_price_component_ids),
        set(&["psu1", "cooler1", "case1"])
    );
    assert!(config.incomparable_price_component_ids.contains(&"psu1"));
}

#[test]
fn prices_in_another_currency_do_not_fill_a_missing_requested_currency() {
    let catalog = Standard {
        price_currency: Currency::Usd,
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert!(result.configs[0].total.is_none());
    assert_eq!(
        result.configs[0].financial_status,
        FinancialStatus::Indeterminate
    );
}

#[test]
fn cheapest_price_record_is_used_deterministically() {
    let catalog = Standard {
        extra_prices: vec![make_price("cpu1", 1)],
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert_eq!(cents(0, &result), 180_001);
}

#[test]
fn cpu_motherboard_socket_incompatibility_rejects_build() {
    let catalog = Standard {
        cpu_socket: Some("AM4"),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert_eq!(result.rejected.len(), 1);
    assert_eq!(result.rejected[0].reason, "incompatible");
    assert_eq!(result.rejected[0].detail, "socket mismatch");
}

#[test]
fn cpu_motherboard_platform_incompatibility_rejects_build() {
    let catalog = Standard {
        cpu_socket: None,
        mb_socket: None,
        cpu_platform: Platform::AmdAm4,
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert_eq!(result.rejected[0].detail, "platform mismatch");
}

#[test]
fn ram_incompatibility_rejects_build() {
    let catalog = Standard {
        ram_specs: Some(vec![("ram_type", "DDR4"), ("power_draw_watts", "10")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert_eq!(result.rejected[0].reason, "incompatible");
    assert_eq!(result.rejected[0].detail, "memory type mismatch");
}

#[test]
fn psu_insufficiency_rejects_build_when_power_data_exists() {
    let catalog = Standard {
        cpu_specs: Some(vec![
            ("power_draw_watts", "500"),
            ("integrated_graphics", "yes"),
        ]),
        mb_specs: Some(vec![
            ("ram_type", "DDR5"),
            ("ram_slots", "4"),
            ("power_draw_watts", "50"),
        ]),
        ram_specs: Some(vec![("ram_type", "DDR5"), ("power_draw_watts", "30")]),
        storage_specs: Some(vec![("power_draw_watts", "20")]),
        psu_specs: Some(vec![("wattage", "500")]),
        cooler_specs: Some(vec![("socket", "AM5"), ("cooling_capacity_watts", "600")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert_eq!(result.rejected[0].reason, "psu_insufficient");
    assert!(result.rejected[0].detail.contains("below the required"));
}

#[test]
fn psu_meeting_estimate_plus_safety_margin_is_adequate_by_model() {
    let catalog = Standard {
        cpu_specs: Some(vec![
            ("power_draw_watts", "500"),
            ("integrated_graphics", "yes"),
        ]),
        mb_specs: Some(vec![
            ("ram_type", "DDR5"),
            ("ram_slots", "4"),
            ("power_draw_watts", "50"),
            ("form_factor", "ATX"),
        ]),
        ram_specs: Some(vec![("ram_type", "DDR5"), ("power_draw_watts", "30")]),
        storage_specs: Some(vec![("power_draw_watts", "20")]),
        psu_specs: Some(vec![("wattage", "800")]),
        cooler_specs: Some(vec![("socket", "AM5")]),
        case_specs: Some(vec![("form_factor", "ATX")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert_eq!(config.psu_adequacy(), PsuAdequacy::AdequateByModel);
    assert_eq!(config.psu_assessment.subtotal_watts, 610);
    assert_eq!(config.psu_assessment.required_watts, 793);
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
}

#[test]
fn unknown_compatibility_is_not_reported_as_confirmed() {
    let catalog = Standard {
        cpu_socket: None,
        mb_socket: None,
        cpu_platform: Platform::Unknown,
        mb_platform: Platform::Unknown,
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.compatibility, CompatStatus::Unknown);
    assert!(
        config
            .compatibility_notes
            .contains(&"insufficient data for socket/platform")
    );
    assert_eq!(config.financial_status, FinancialStatus::WithinBudget);
    assert!(result.rejected.is_empty());
}

#[test]
fn unknown_ram_data_is_not_reported_as_confirmed() {
    let catalog = Standard {
        ram_specs: Some(vec![("power_draw_watts", "10")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.compatibility, CompatStatus::Unknown);
    assert_eq!(
        config.compatibility_notes,
        ["insufficient data for ram type"]
    );
}

#[test]
fn missing_cpu_power_keeps_compatibility_but_keeps_psu_unknown() {
    let catalog = Standard {
        cpu_specs: Some(vec![("integrated_graphics", "yes")]),
        mb_specs: Some(vec![("ram_type", "DDR5"), ("ram_slots", "4")]),
        ram_specs: Some(vec![("ram_type", "DDR5")]),
        storage_specs: Some(vec![]),
        psu_specs: Some(vec![("wattage", "650")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert!(config.compatibility_notes.is_empty());
    assert_eq!(config.psu_adequacy(), PsuAdequacy::Unknown);
    assert_eq!(config.power_missing_component_ids(), ["cpu1"]);
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    assert!(result.rejected.is_empty());
}

#[test]
fn missing_motherboard_ram_and_storage_power_does_not_block_recommendation() {
    let catalog = Standard {
        cpu_specs: Some(vec![("tdp_watts", "85"), ("integrated_graphics", "yes")]),
        mb_specs: Some(vec![("ram_type", "DDR5"), ("ram_slots", "4")]),
        ram_specs: Some(vec![("ram_type", "DDR5")]),
        storage_specs: Some(vec![]),
        psu_specs: Some(vec![("wattage", "500")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert_eq!(config.psu_adequacy(), PsuAdequacy::AdequateByModel);
    assert!(config.power_missing_component_ids().is_empty());
    assert_eq!(config.psu_assessment.required_watts, 176);
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
}

#[test]
fn spec_conflict_is_a_review_reason_even_when_everything_else_passes() {
    let (mut components, prices) = Standard::default().parts();
    components[1].spec_conflicts = vec!["dois valores documentados para o formato".to_owned()];
    let catalog = common::make_catalog(components, prices);
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.spec_conflict_component_ids, ["mb1"]);
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
}

#[test]
fn foreign_currency_price_is_reviewed_as_incomparable() {
    let catalog = Standard {
        prices: Some(vec![
            ("cpu1", 100_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
            ("cooler1", 10_000),
            ("case1", 15_000),
        ]),
        extra_prices: vec![make_price_in("psu1", 25_000, Currency::Usd)],
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert!(config.total.is_none());
    assert_eq!(config.missing_price_component_ids, ["psu1"]);
    assert_eq!(config.incomparable_price_component_ids, ["psu1"]);
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
}

#[test]
fn missing_required_component_returns_specific_rejection() {
    let (components, prices) = Standard::default().parts();
    let components: Vec<_> = components
        .into_iter()
        .filter(|c| c.component_type != ComponentType::Psu)
        .collect();
    let prices = prices
        .into_iter()
        .filter(|p| p.component_id != "psu1")
        .collect();
    let catalog = common::make_catalog(components, prices);
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert_eq!(result.rejected[0].reason, "missing_required");
    assert_eq!(result.rejected[0].detail, "psu");
}

#[test]
fn empty_catalog_has_no_possible_build() {
    let catalog = Catalog::empty(None);
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert_eq!(result.rejected[0].reason, "missing_required");
    assert_eq!(result.rejected[0].detail, "cpu");
}

#[test]
fn ranking_orders_by_price_then_id_across_full_result() {
    let catalog = Standard {
        extra_components: vec![
            am5_cpu("cpu2", "yes"),
            with_specs("st2", Storage, &[("power_draw_watts", "10")]),
        ],
        prices: Some(vec![
            ("cpu1", 100_000),
            ("cpu2", 50_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
            ("st2", 20_000),
            ("psu1", 25_000),
            ("cooler1", 10_000),
            ("case1", 15_000),
        ]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert_eq!(
        ids(&result),
        [
            "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
            "cpu2|mb1|ram1|st2|cooler1|case1|psu1",
            "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
            "cpu1|mb1|ram1|st2|cooler1|case1|psu1",
        ]
    );
    let totals: Vec<u128> = (0..4).map(|i| cents(i, &result)).collect();
    assert_eq!(totals, [230_000, 230_000, 280_000, 280_000]);
}

#[test]
fn prefer_lower_price_false_preserves_legacy_tie_break_order() {
    let catalog = Standard {
        extra_components: vec![with_specs("st2", Storage, &[("power_draw_watts", "10")])],
        prices: Some(vec![
            ("cpu1", 100_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
            ("st2", 20_000),
            ("psu1", 25_000),
            ("cooler1", 10_000),
            ("case1", 15_000),
        ]),
        ..Standard::default()
    }
    .build();
    let mut mount = request();
    mount.prefer_lower_price = false;
    let result = run(&catalog, &mount);
    assert_eq!(
        ids(&result),
        [
            "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
            "cpu1|mb1|ram1|st2|cooler1|case1|psu1",
        ]
    );
}

fn limit_catalog() -> Catalog {
    Standard {
        extra_components: vec![am5_cpu("cpu2", "no"), am5_board("mb2")],
        include_gpu: true,
        prices: Some(vec![
            ("cpu1", 100_000),
            ("cpu2", 100_000),
            ("mb1", 80_000),
            ("mb2", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
            ("psu1", 25_000),
            ("cooler1", 10_000),
            ("case1", 15_000),
            ("gpu1", 15_000),
        ]),
        ..Standard::default()
    }
    .build()
}

#[test]
fn search_limit_is_reported_and_stops_generation() {
    let catalog = limit_catalog();
    // Das seis montagens, três são confirmadas: ficam todas, e as incertas são cortadas.
    let result = generate(&catalog, &request(), 2).unwrap();
    assert!(result.limit_reached);
    assert_eq!(result.configs.len(), 3);
    assert!(
        result
            .configs
            .iter()
            .all(|config| config.compatibility == CompatStatus::Confirmed)
    );
}

#[test]
fn zero_max_combos_means_unlimited() {
    let catalog = limit_catalog();
    let result = generate(&catalog, &request(), 0).unwrap();
    assert!(!result.limit_reached);
    // cpu2 exige placa (2 montagens); cpu1, com gráficos integrados, entra com e sem ela (4).
    assert_eq!(result.configs.len(), 6);
    let gpu_builds: Vec<_> = result
        .configs
        .iter()
        .filter(|c| c.cpu.id == "cpu2")
        .collect();
    assert_eq!(gpu_builds.len(), 2);
    assert!(
        gpu_builds
            .iter()
            .all(|c| c.gpu.is_some_and(|g| g.id == "gpu1"))
    );
    let without_card = result
        .configs
        .iter()
        .filter(|c| c.cpu.id == "cpu1" && c.gpu.is_none())
        .count();
    assert_eq!(without_card, 2);
}

#[test]
fn must_use_existing_pins_the_requested_component() {
    let catalog = standard();
    let mut mount = request();
    mount.must_use_existing = vec!["cpu1".to_owned()];
    let result = generate(&catalog, &mount, DEFAULT_MAX_COMBOS).unwrap();
    assert_eq!(result.configs.len(), 1);
    assert_eq!(result.configs[0].cpu.id, "cpu1");
}

#[test]
fn optional_components_use_first_candidate_and_are_priced() {
    let catalog = Standard {
        cpu_specs: Some(vec![
            ("power_draw_watts", "120"),
            ("integrated_graphics", "no"),
        ]),
        extra_components: vec![
            with_specs(
                "gpu1",
                Gpu,
                &[("power_draw_watts", "150"), ("interface", "PCIe 3.0 x16")],
            ),
            with_specs(
                "gpu2",
                Gpu,
                &[("power_draw_watts", "200"), ("interface", "PCIe 3.0 x16")],
            ),
            with_socket(
                "cooler_alt",
                ComponentType::Cooler,
                "AM5",
                &[("socket", "AM5"), ("power_draw_watts", "5")],
            ),
            with_specs(
                "case_alt",
                ComponentType::Case,
                &[("form_factor", "ATX"), ("power_draw_watts", "10")],
            ),
        ],
        extra_prices: vec![
            make_price("gpu1", 200_000),
            make_price("gpu2", 999_999),
            make_price("cooler_alt", 15_000),
            make_price("case_alt", 20_000),
        ],
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.gpu.unwrap().id, "gpu1");
    assert_eq!(config.cooler.unwrap().id, "cooler1");
    assert_eq!(config.case.id, "case1");
    assert!(config.total.is_some());
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
}

#[test]
fn generation_is_deterministic() {
    let catalog = standard();
    let now = 1_700_000_000_000_000;
    let first = montador_backend::mounting::generator::generate_at(
        &catalog,
        &request(),
        DEFAULT_MAX_COMBOS,
        now,
    );
    let second = montador_backend::mounting::generator::generate_at(
        &catalog,
        &request(),
        DEFAULT_MAX_COMBOS,
        now,
    );
    assert_eq!(first, second);
}

#[test]
fn large_exact_monetary_values_are_preserved() {
    let catalog = Standard {
        prices: Some(vec![
            ("cpu1", 900_000_000_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
            ("psu1", 25_000),
            ("cooler1", 10_000),
            ("case1", 15_000),
        ]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &MountRequest::new(1_000_000_000_000));
    assert_eq!(cents(0, &result), 900_000_180_000);
}

#[test]
fn stale_prices_are_exposed_without_changing_the_known_total() {
    let (components, prices) = Standard::default().parts();
    let catalog = Catalog::new(CatalogParts {
        components,
        prices,
        updated_at: Some("2024-03-01T00:00:00Z".to_owned()),
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .unwrap();
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert_eq!(config.total.unwrap().amount_cents, 280_000);
    assert_eq!(config.known_subtotal.amount_cents, 280_000);
    assert_eq!(
        set(&config.stale_price_component_ids),
        set(&ALL_STANDARD_IDS)
    );
}

// ---- test_phase4_requirements.py

fn big_request() -> MountRequest {
    MountRequest::new(10_000_000)
}

fn no_igpu(extra: Standard) -> Catalog {
    Standard {
        cpu_specs: Some(vec![
            ("power_draw_watts", "105"),
            ("integrated_graphics", "no"),
        ]),
        include_gpu: true,
        ..extra
    }
    .build()
}

#[test]
fn cpu_without_integrated_graphics_requires_a_discrete_gpu() {
    let catalog = no_igpu(Standard {
        gpu_specs: Some(vec![
            ("power_draw_watts", "75"),
            ("interface", "PCIe 3.0 x16"),
        ]),
        ..Standard::default()
    });
    let result = run(&catalog, &big_request());
    assert!(result.rejected.is_empty());
    assert_eq!(result.configs.len(), 1);
    let config = &result.configs[0];
    assert_eq!(config.gpu.unwrap().id, "gpu1");
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
    assert_eq!(config.id, "cpu1|mb1|ram1|st1|gpu1|cooler1|case1|psu1");
}

#[test]
fn unknown_integrated_graphics_without_a_gpu_is_rejected() {
    let catalog = Standard {
        cpu_specs: Some(vec![("power_draw_watts", "105")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &big_request());
    assert!(result.configs.is_empty());
    assert!(has_rejection(&result, "missing_required", "gpu"));
}

#[test]
fn unknown_integrated_graphics_with_a_gpu_still_selects_the_card() {
    let catalog = Standard {
        cpu_specs: Some(vec![("power_draw_watts", "105")]),
        include_gpu: true,
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &big_request());
    assert!(!result.configs.is_empty());
    assert!(result.configs.iter().all(|c| c.gpu.is_some()));
}

#[test]
fn cpu_with_confirmed_integrated_graphics_needs_no_discrete_gpu() {
    let catalog = Standard {
        cpu_specs: Some(vec![
            ("power_draw_watts", "65"),
            ("integrated_graphics", "yes"),
        ]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &big_request());
    assert!(result.configs[0].gpu.is_none());
}

#[test]
fn gpu_without_documented_interface_is_a_review_not_a_recommendation() {
    let catalog = no_igpu(Standard {
        gpu_specs: Some(vec![("power_draw_watts", "75")]),
        ..Standard::default()
    });
    let result = run(&catalog, &big_request());
    assert_eq!(result.configs.len(), 1);
    let config = &result.configs[0];
    assert!(config.gpu.is_some());
    assert_eq!(config.compatibility, CompatStatus::Unknown);
    assert!(
        config
            .compatibility_notes
            .contains(&"insufficient data for gpu interface")
    );
    assert_eq!(config.recommendation_status, RecommendationStatus::Review);
}

#[test]
fn gpu_with_non_pci_express_interface_is_rejected() {
    let catalog = no_igpu(Standard {
        gpu_specs: Some(vec![("power_draw_watts", "75"), ("interface", "AGP 8x")]),
        ..Standard::default()
    });
    let result = run(&catalog, &big_request());
    assert!(result.configs.is_empty());
    assert!(has_rejection(
        &result,
        "incompatible",
        "gpu interface is not pci express"
    ));
}

#[test]
fn cooler_socket_mismatch_is_rejected() {
    let catalog = Standard {
        cooler_specs: Some(vec![("socket", "AM4")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &big_request());
    assert!(result.configs.is_empty());
    assert!(has_rejection(
        &result,
        "incompatible",
        "cooler socket mismatch"
    ));
}

#[test]
fn case_incompatible_with_motherboard_is_rejected() {
    let catalog = Standard {
        case_specs: Some(vec![("form_factor", "Mini-ITX")]),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &big_request());
    assert!(result.configs.is_empty());
    assert!(has_rejection(
        &result,
        "incompatible",
        "case form factor incompatible"
    ));
}

#[test]
fn total_includes_gpu_cooler_and_case() {
    let catalog = no_igpu(Standard {
        prices: Some(vec![
            ("cpu1", 100_000),
            ("mb1", 80_000),
            ("ram1", 30_000),
            ("st1", 20_000),
            ("psu1", 25_000),
            ("cooler1", 10_000),
            ("case1", 15_000),
            ("gpu1", 50_000),
        ]),
        ..Standard::default()
    });
    let result = run(&catalog, &big_request());
    let config = &result.configs[0];
    assert_eq!(config.total.unwrap().amount_cents, 330_000);
    let selected: BTreeSet<&str> = config
        .selected_components()
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(
        selected,
        set(&[
            "cpu1", "mb1", "ram1", "st1", "gpu1", "cooler1", "case1", "psu1"
        ])
    );
}

#[test]
fn build_id_contains_every_selected_component() {
    let catalog = no_igpu(Standard::default());
    let result = run(&catalog, &big_request());
    for config in &result.configs {
        let stacked: Vec<&str> = config.id.split('|').collect();
        let selected: Vec<&str> = config
            .selected_components()
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(stacked, selected);
        assert_eq!(stacked.iter().collect::<BTreeSet<_>>().len(), stacked.len());
    }
}

#[test]
fn complete_recommended_configuration_has_every_required_component() {
    let catalog = standard();
    let result = run(&catalog, &big_request());
    let config = &result.configs[0];
    assert!(!config.ram.is_empty());
    assert!(!config.storage.is_empty());
    assert!(config.gpu.is_none());
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
    let rules: BTreeSet<&str> = config.checks.iter().map(|c| c.rule).collect();
    assert_eq!(
        rules,
        set(&["cpu_motherboard", "ram", "cooler", "case", "cooler_case"])
    );
}

// ---- test_ranking.py

fn seven_prices() -> Vec<(&'static str, u64)> {
    vec![
        ("cpu1", 100_000),
        ("mb1", 80_000),
        ("ram1", 30_000),
        ("st1", 20_000),
        ("psu1", 25_000),
        ("cooler1", 10_000),
        ("case1", 15_000),
    ]
}

#[test]
fn unknown_total_is_ranked_after_known_total() {
    let catalog = Standard {
        extra_components: vec![am5_cpu("cpu2", "yes")],
        prices: Some(seven_prices()),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert_eq!(
        ids(&result),
        [
            "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
            "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
        ]
    );
    assert!(result.configs[0].total.is_some());
    assert!(result.configs[1].total.is_none());
    assert_eq!(
        result.configs[1].financial_status,
        FinancialStatus::Indeterminate
    );
}

#[test]
fn unknown_compatibility_is_ranked_after_confirmed_even_if_cheaper() {
    let mut prices = seven_prices();
    prices.push(("cpu2", 50_000));
    let catalog = Standard {
        extra_components: vec![with_specs(
            "cpu2",
            Cpu,
            &[("power_draw_watts", "120"), ("integrated_graphics", "yes")],
        )],
        prices: Some(prices),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &request());
    assert_eq!(
        ids(&result),
        [
            "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
            "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
        ]
    );
    assert_eq!(cents(0, &result), 280_000);
    assert_eq!(cents(1, &result), 230_000);
    assert_eq!(result.configs[0].compatibility, CompatStatus::Confirmed);
    assert_eq!(result.configs[1].compatibility, CompatStatus::Unknown);
}

#[test]
fn over_budget_is_ranked_before_financially_indeterminate() {
    let catalog = Standard {
        extra_components: vec![am5_cpu("cpu2", "yes")],
        prices: Some(seven_prices()),
        ..Standard::default()
    }
    .build();
    let result = run(&catalog, &MountRequest::new(100_000));
    assert_eq!(
        ids(&result),
        [
            "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
            "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
        ]
    );
    assert_eq!(
        result.configs[0].financial_status,
        FinancialStatus::OverBudget
    );
    assert_eq!(
        result.configs[1].financial_status,
        FinancialStatus::Indeterminate
    );
}

#[test]
fn ranking_is_deterministic_when_reapplied() {
    let catalog = standard();
    let mut result = run(&catalog, &request());
    let before = ids(&result);
    rank_configs(&mut result.configs);
    assert_eq!(ids(&result), before);
}

// ---- test_reporting.py

#[test]
fn no_config_details_counts_each_psu_state_separately() {
    let catalog = standard();
    let base = run(&catalog, &request()).configs.remove(0);
    let with_adequacy = |adequacy| {
        let mut config = base.clone();
        config.psu_assessment.adequacy = adequacy;
        config.recommendation_status = RecommendationStatus::Review;
        config
    };
    let result = GenerationResult {
        configs: vec![
            with_adequacy(PsuAdequacy::AdequateByModel),
            with_adequacy(PsuAdequacy::Confirmed),
            with_adequacy(PsuAdequacy::Unknown),
        ],
        ..GenerationResult::default()
    };
    let details = no_config_details(&result, &Catalog::empty(None));
    assert!(details.contains("fonte adequada pelo modelo=1"));
    assert!(details.contains("fonte confirmada=1"));
    assert!(details.contains("fonte desconhecida=1"));
    assert!(details.contains("fonte insuficiente=0"));
}

#[test]
fn a_boxed_cooler_replaces_the_purchase() {
    let (mut components, prices) = Standard::default().parts();
    let with_purchase = run(
        &common::make_catalog(components.clone(), prices.clone()),
        &request(),
    )
    .configs[0]
        .total
        .unwrap()
        .amount_cents;
    components[0].included_cooler = Some(common::included_cooler(60));
    // Nem precisa existir cooler no catálogo.
    components.retain(|component| component.id != "cooler1");
    let prices: Vec<_> = prices
        .into_iter()
        .filter(|price| price.component_id != "cooler1")
        .collect();
    let catalog = common::make_catalog(components.clone(), prices.clone());
    let result = run(&catalog, &request());
    let config = &result.configs[0];
    assert!(config.cooler.is_none());
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert_eq!(config.total.unwrap().amount_cents, with_purchase - 10_000);
    assert!(!config.id.contains("cooler"));

    // Alto demais para o gabinete: não vira montagem.
    components[0].included_cooler = Some(common::included_cooler(161));
    let catalog = common::make_catalog(components, prices);
    let result = run(&catalog, &request());
    assert!(result.configs.is_empty());
    assert!(
        result
            .rejected
            .iter()
            .any(|rejection| rejection.detail == "cooler is taller than the case allows")
    );
}
