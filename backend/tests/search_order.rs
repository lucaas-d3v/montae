//! B3: a busca não depende da ordem do JSON, considera todas as CPUs e GPUs mesmo quando o limite
//! de combinações é atingido, poda por orçamento antes do produto cartesiano e trata peça
//! indisponível quando observada como revisão, nunca como recomendação.

mod common;

use std::collections::BTreeSet;

use common::{make_catalog, make_price, with_socket, with_specs};
use montador_backend::catalog::Catalog;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{ComponentType, Platform, RecommendationStatus};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::PriceRecord;
use montador_backend::mounting::build::GenerationResult;
use montador_backend::mounting::generator::generate_at;

use ComponentType::{Case, Cooler, Cpu, Gpu, Motherboard, Psu, Ram, Storage};

const NOW: i64 = 1_700_000_000_000_000;

fn cpu(id: &str, integrated: &str) -> Component {
    Component {
        platform: Platform::AmdAm5,
        ..with_socket(
            id,
            Cpu,
            "AM5",
            &[
                ("power_draw_watts", "65"),
                ("integrated_graphics", integrated),
            ],
        )
    }
}

fn board(id: &str) -> Component {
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
                ("form_factor", "ATX"),
            ],
        )
    }
}

fn part(id: &str, component_type: ComponentType) -> Component {
    match component_type {
        Ram => with_specs(id, Ram, &[("ram_type", "DDR5"), ("power_draw_watts", "10")]),
        Storage => with_specs(id, Storage, &[("power_draw_watts", "10")]),
        Gpu => with_specs(
            id,
            Gpu,
            &[("interface", "PCIe 4.0 x16"), ("power_draw_watts", "120")],
        ),
        Cooler => with_socket(
            id,
            Cooler,
            "AM5",
            &[("socket", "AM5"), ("cooling_capacity_watts", "150")],
        ),
        Case => with_specs(id, Case, &[("form_factor", "ATX")]),
        Psu => with_specs(id, Psu, &[("wattage", "650")]),
        _ => unreachable!("use cpu() ou board()"),
    }
}

/// Três CPUs (duas sem iGPU), duas opções de cada peça e duas GPUs, com preços distintos.
fn parts() -> (Vec<Component>, Vec<PriceRecord>) {
    let components = vec![
        cpu("cpu-a", "no"),
        cpu("cpu-b", "yes"),
        cpu("cpu-c", "no"),
        board("mb-a"),
        board("mb-b"),
        part("ram-a", Ram),
        part("ram-b", Ram),
        part("st-a", Storage),
        part("st-b", Storage),
        part("gpu-a", Gpu),
        part("gpu-b", Gpu),
        part("cooler-a", Cooler),
        part("cooler-b", Cooler),
        part("case-a", Case),
        part("case-b", Case),
        part("psu-a", Psu),
        part("psu-b", Psu),
    ];
    let prices = [
        ("cpu-a", 90_000),
        ("cpu-b", 110_000),
        ("cpu-c", 70_000),
        ("mb-a", 80_000),
        ("mb-b", 60_000),
        ("ram-a", 30_000),
        ("ram-b", 35_000),
        ("st-a", 20_000),
        ("st-b", 25_000),
        ("gpu-a", 150_000),
        ("gpu-b", 120_000),
        ("cooler-a", 10_000),
        ("cooler-b", 12_000),
        ("case-a", 15_000),
        ("case-b", 18_000),
        ("psu-a", 25_000),
        ("psu-b", 30_000),
    ]
    .into_iter()
    .map(|(id, cents)| make_price(id, cents))
    .collect();
    (components, prices)
}

fn forward() -> Catalog {
    let (components, prices) = parts();
    make_catalog(components, prices)
}

fn reversed() -> Catalog {
    let (components, prices) = parts();
    make_catalog(
        components.into_iter().rev().collect(),
        prices.into_iter().rev().collect(),
    )
}

fn run(catalog: &Catalog, budget: u128, max_combos: u64) -> GenerationResult<'_> {
    generate_at(catalog, &MountRequest::new(budget), max_combos, NOW).unwrap()
}

fn config_ids(result: &GenerationResult<'_>) -> Vec<String> {
    result
        .configs
        .iter()
        .map(|config| config.id.clone())
        .collect()
}

fn cpus(result: &GenerationResult<'_>) -> BTreeSet<String> {
    result
        .configs
        .iter()
        .map(|config| config.cpu.id.clone())
        .collect()
}

#[test]
fn result_does_not_depend_on_catalog_order() {
    let (forward, reversed) = (forward(), reversed());
    for max_combos in [0, 3, 7, 40] {
        for budget in [100_000, 330_000, 420_000, 10_000_000] {
            let left = run(&forward, budget, max_combos);
            let right = run(&reversed, budget, max_combos);
            assert_eq!(
                config_ids(&left),
                config_ids(&right),
                "orçamento {budget}, limite {max_combos}"
            );
            assert_eq!(left.limit_reached, right.limit_reached);
            assert_eq!(left.generated_total(), right.generated_total());
        }
    }
}

#[test]
fn every_gpu_is_considered_for_a_cpu_without_igpu() {
    let catalog = forward();
    let result = run(&catalog, 10_000_000, 0);
    for cpu in ["cpu-a", "cpu-c"] {
        let gpus: BTreeSet<&str> = result
            .configs
            .iter()
            .filter(|config| config.cpu.id == cpu)
            .map(|config| config.gpu.expect("CPU sem iGPU exige GPU").id.as_str())
            .collect();
        assert_eq!(gpus, BTreeSet::from(["gpu-a", "gpu-b"]), "{cpu}");
    }
    assert!(
        result
            .configs
            .iter()
            .filter(|config| config.cpu.id == "cpu-b")
            .all(|config| config.gpu.is_none())
    );
}

#[test]
fn every_cpu_is_considered_when_the_limit_is_reached() {
    // 2 placas × 2 RAM × 2 SSD × 2 coolers × 2 gabinetes × 2 fontes = 64 por CPU e GPU.
    let catalog = forward();
    let result = run(&catalog, 10_000_000, 9);
    assert!(result.limit_reached);
    assert_eq!(result.generated_total(), 9);
    assert_eq!(
        cpus(&result),
        BTreeSet::from(["cpu-a".to_owned(), "cpu-b".to_owned(), "cpu-c".to_owned()])
    );
    // Dentro do limite, as combinações mais baratas de cada CPU vêm primeiro.
    let cheapest = result
        .configs
        .iter()
        .filter(|config| config.cpu.id == "cpu-b")
        .map(|config| config.total.unwrap().amount_cents)
        .min()
        .unwrap();
    assert_eq!(
        cheapest,
        110_000 + 60_000 + 30_000 + 20_000 + 10_000 + 15_000 + 25_000
    );
}

#[test]
fn parts_that_cannot_fit_the_budget_are_pruned_before_the_product() {
    // Mais barata com cpu-b (iGPU): 110 + 60 + 30 + 20 + 10 + 15 + 25 = R$ 2.700.
    // Mais barata com GPU: cpu-c + gpu-b = 70 + 120 + 60 + 30 + 20 + 10 + 15 + 25 = R$ 3.500.
    let catalog = forward();
    // Com o limite curto, ele é gasto só em peças que cabem: as CPUs sem iGPU não cabem com GPU
    // nenhuma e ficam de fora.
    let tight = run(&catalog, 300_000, 10);
    assert!(tight.limit_reached);
    assert_eq!(cpus(&tight), BTreeSet::from(["cpu-b".to_owned()]));
    for config in &tight.configs {
        assert!(config.total.unwrap().amount_cents <= 300_000);
    }
    // Sem limite, as montagens que não cabem voltam como revisão acima do orçamento, depois das
    // que cabem.
    let full = run(&catalog, 300_000, 0);
    assert!(!full.limit_reached);
    assert_eq!(cpus(&full).len(), 3);
    assert_eq!(
        full.generated_total(),
        run(&catalog, 10_000_000, 0).generated_total()
    );
    let first_over = full
        .configs
        .iter()
        .position(|config| config.total.unwrap().amount_cents > 300_000)
        .unwrap();
    assert!(
        full.configs[..first_over]
            .iter()
            .all(|config| config.cpu.id == "cpu-b")
    );
}

#[test]
fn budget_below_the_cheapest_build_still_returns_over_budget_reviews() {
    let catalog = forward();
    let result = run(&catalog, 100_000, 0);
    assert!(!result.configs.is_empty());
    assert!(
        result
            .configs
            .iter()
            .all(|config| config.recommendation_status == RecommendationStatus::Review)
    );
    // Sem nada que caiba, a busca volta a considerar tudo, com as mais baratas primeiro.
    assert_eq!(result.configs[0].total.unwrap().amount_cents, 270_000);
    assert_eq!(cpus(&result).len(), 3);
}

#[test]
fn out_of_stock_price_makes_the_build_a_review() {
    let (components, mut prices) = parts();
    for price in &mut prices {
        if price.component_id == "ram-a" {
            price.in_stock = Some(false);
        }
    }
    let catalog = make_catalog(components, prices);
    let result = run(&catalog, 10_000_000, 0);
    for config in &result.configs {
        let uses_ram_a = config.ram[0].id == "ram-a";
        assert_eq!(
            config.out_of_stock_component_ids,
            if uses_ram_a { vec!["ram-a"] } else { vec![] }
        );
        if uses_ram_a {
            assert_eq!(config.recommendation_status, RecommendationStatus::Review);
        }
    }
    assert!(
        result
            .configs
            .iter()
            .any(|config| config.recommendation_status == RecommendationStatus::Recommended)
    );
}

#[test]
fn unknown_availability_does_not_block_a_recommendation() {
    let (components, mut prices) = parts();
    for price in &mut prices {
        price.in_stock = None;
    }
    let catalog = make_catalog(components, prices);
    let result = run(&catalog, 10_000_000, 0);
    assert!(
        result
            .configs
            .iter()
            .all(|config| config.out_of_stock_component_ids.is_empty())
    );
    assert_eq!(
        result.configs[0].recommendation_status,
        RecommendationStatus::Recommended
    );
}
