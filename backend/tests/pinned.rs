//! B2: peças fixadas em `must_use_existing` entram em toda montagem gerada; o motor completa o resto
//! com as mesmas regras de compatibilidade, fonte, preço e frescor.

mod common;

use common::{make_catalog, make_price, with_socket, with_specs};
use montador_backend::catalog::Catalog;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{
    CompatStatus, ComponentType, FinancialStatus, Platform, RecommendationStatus,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::PriceRecord;
use montador_backend::mounting::build::GenerationResult;
use montador_backend::mounting::generator::{MountOptionError, generate_at};

use ComponentType::{Case, Cooler, Cpu, Gpu, Motherboard, Psu, Ram, Storage};

const NOW: i64 = 1_700_000_000_000_000;

fn cpu(id: &str, socket: &str, platform: Platform, integrated: &str) -> Component {
    Component {
        platform,
        ..with_socket(
            id,
            Cpu,
            socket,
            &[
                ("power_draw_watts", "65"),
                ("integrated_graphics", integrated),
            ],
        )
    }
}

fn board(id: &str, socket: &str, platform: Platform) -> Component {
    Component {
        platform,
        ..with_socket(
            id,
            Motherboard,
            socket,
            &[
                ("ram_type", "DDR5"),
                ("ram_slots", "4"),
                ("power_draw_watts", "50"),
                ("form_factor", "ATX"),
            ],
        )
    }
}

fn parts() -> (Vec<Component>, Vec<PriceRecord>) {
    let components = vec![
        cpu("cpu-a", "AM5", Platform::AmdAm5, "no"),
        cpu("cpu-b", "AM5", Platform::AmdAm5, "yes"),
        board("mb-a", "AM5", Platform::AmdAm5),
        board("mb-b", "AM5", Platform::AmdAm5),
        board("mb-am4", "AM4", Platform::AmdAm4),
        with_specs(
            "ram-a",
            Ram,
            &[("ram_type", "DDR5"), ("power_draw_watts", "10")],
        ),
        with_specs(
            "ram-b",
            Ram,
            &[("ram_type", "DDR5"), ("power_draw_watts", "10")],
        ),
        with_specs("st-a", Storage, &[("power_draw_watts", "10")]),
        with_specs("st-sem-preco", Storage, &[("power_draw_watts", "10")]),
        with_specs(
            "gpu-a",
            Gpu,
            &[("interface", "PCIe 4.0 x16"), ("power_draw_watts", "120")],
        ),
        with_specs(
            "gpu-b",
            Gpu,
            &[("interface", "PCIe 4.0 x16"), ("power_draw_watts", "120")],
        ),
        with_socket(
            "cooler-a",
            Cooler,
            "AM5",
            &[("socket", "AM5"), ("cooling_capacity_watts", "150")],
        ),
        with_specs("case-a", Case, &[("form_factor", "ATX")]),
        with_specs("psu-a", Psu, &[("wattage", "650")]),
        with_specs("psu-b", Psu, &[("wattage", "750")]),
        with_specs("monitor", ComponentType::Other, &[]),
    ];
    let prices = [
        ("cpu-a", 90_000),
        ("cpu-b", 110_000),
        ("mb-a", 80_000),
        ("mb-b", 60_000),
        ("mb-am4", 50_000),
        ("ram-a", 30_000),
        ("ram-b", 35_000),
        ("st-a", 20_000),
        ("gpu-a", 150_000),
        ("gpu-b", 120_000),
        ("cooler-a", 10_000),
        ("case-a", 15_000),
        ("psu-a", 25_000),
        ("psu-b", 30_000),
        ("monitor", 70_000),
    ]
    .into_iter()
    .map(|(id, cents)| make_price(id, cents))
    .collect();
    (components, prices)
}

fn catalog() -> Catalog {
    let (components, prices) = parts();
    make_catalog(components, prices)
}

fn pinned(budget: u128, ids: &[&str]) -> MountRequest {
    let mut request = MountRequest::new(budget);
    request.must_use_existing = ids.iter().map(|&id| id.to_owned()).collect();
    request
}

fn run<'a>(catalog: &'a Catalog, request: &MountRequest) -> GenerationResult<'a> {
    generate_at(catalog, request, 0, NOW).unwrap()
}

#[test]
fn pinned_parts_are_in_every_generated_build_and_the_rest_is_completed() {
    let catalog = catalog();
    let result = run(&catalog, &pinned(10_000_000, &["cpu-a", "mb-b"]));
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.cpu.id, "cpu-a");
        assert_eq!(config.motherboard.id, "mb-b");
    }
    // O resto é completado com todas as opções: as duas GPUs, RAMs e fontes aparecem.
    let gpus: std::collections::BTreeSet<&str> = result
        .configs
        .iter()
        .map(|config| config.gpu.unwrap().id.as_str())
        .collect();
    assert_eq!(gpus.len(), 2);
    assert!(
        result
            .configs
            .iter()
            .any(|config| config.recommendation_status == RecommendationStatus::Recommended)
    );
}

#[test]
fn a_pinned_gpu_is_used_even_with_an_igpu_cpu() {
    let catalog = catalog();
    let result = run(&catalog, &pinned(10_000_000, &["cpu-b", "gpu-a"]));
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.cpu.id, "cpu-b");
        assert_eq!(config.gpu.unwrap().id, "gpu-a");
    }
}

#[test]
fn a_complete_build_from_pinned_parts_only_is_evaluated_alone() {
    let catalog = catalog();
    let ids = [
        "cpu-a", "mb-a", "ram-b", "st-a", "gpu-b", "cooler-a", "case-a", "psu-b",
    ];
    let result = run(&catalog, &pinned(10_000_000, &ids));
    assert_eq!(result.configs.len(), 1);
    let config = &result.configs[0];
    assert_eq!(
        config.id,
        "cpu-a|mb-a|ram-b|st-a|gpu-b|cooler-a|case-a|psu-b"
    );
    assert_eq!(config.compatibility, CompatStatus::Confirmed);
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
    assert_eq!(
        config.total.unwrap().amount_cents,
        90_000 + 80_000 + 35_000 + 20_000 + 120_000 + 10_000 + 15_000 + 30_000
    );
}

#[test]
fn incompatible_pinned_parts_generate_nothing_and_say_why() {
    let catalog = catalog();
    let result = run(&catalog, &pinned(10_000_000, &["cpu-a", "mb-am4"]));
    assert!(result.configs.is_empty());
    assert!(
        result
            .rejected
            .iter()
            .all(|rejection| rejection.reason == "incompatible")
    );
    assert!(
        result
            .rejected
            .iter()
            .any(|rejection| rejection.detail.contains("socket"))
    );
}

#[test]
fn a_pinned_part_without_price_makes_the_total_unknown_not_zero() {
    let catalog = catalog();
    let result = run(&catalog, &pinned(10_000_000, &["st-sem-preco"]));
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.storage[0].id, "st-sem-preco");
        assert!(config.total.is_none());
        assert_eq!(config.financial_status, FinancialStatus::Indeterminate);
        assert_eq!(config.missing_price_component_ids, ["st-sem-preco"]);
        assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    }
}

#[test]
fn a_pinned_part_over_budget_is_kept_as_an_over_budget_review() {
    let catalog = catalog();
    // A placa mais cara não cabe em R$ 2.700, mas foi exigida: entra, acima do orçamento.
    let result = run(&catalog, &pinned(270_000, &["cpu-b", "mb-a"]));
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.motherboard.id, "mb-a");
        // O armazenamento sem preço deixa o total desconhecido; os demais passam do orçamento.
        assert_ne!(config.financial_status, FinancialStatus::WithinBudget);
    }
    assert!(
        result
            .configs
            .iter()
            .any(|config| config.financial_status == FinancialStatus::OverBudget)
    );
}

#[test]
fn a_pinned_out_of_stock_part_is_a_review() {
    let (components, mut prices) = parts();
    for price in &mut prices {
        if price.component_id == "ram-a" {
            price.in_stock = Some(false);
        }
    }
    let catalog = make_catalog(components, prices);
    let result = run(&catalog, &pinned(10_000_000, &["ram-a"]));
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.out_of_stock_component_ids, ["ram-a"]);
        assert_eq!(config.recommendation_status, RecommendationStatus::Review);
    }
}

#[test]
fn invalid_pins_are_explicit_errors() {
    let catalog = catalog();
    let error = |ids: &[&str]| {
        generate_at(&catalog, &pinned(300_000, ids), 0, NOW).expect_err("deveria falhar")
    };
    assert_eq!(
        error(&["cpu-a", "nao-existe", "outro"]),
        MountOptionError::UnknownIds(vec![(1, "nao-existe".to_owned()), (2, "outro".to_owned())])
    );
    assert_eq!(
        error(&["cpu-a", "mb-a", "cpu-a"]),
        MountOptionError::DuplicateIds(vec![(2, "cpu-a".to_owned())])
    );
    assert_eq!(
        error(&["cpu-a", "cpu-b"]),
        MountOptionError::MoreThanOne {
            component_type: Cpu,
            ids: vec!["cpu-a".to_owned(), "cpu-b".to_owned()],
        }
    );
    assert_eq!(
        error(&["monitor"]),
        MountOptionError::NotABuildPart("monitor".to_owned())
    );
}
