//! As três opções em destaque (`mounting::picks`) sobre o catálogo versionado.

use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{ComponentType, RecommendationStatus};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::generator::{Candidate, DEFAULT_MAX_COMBOS, search_at};
use montador_backend::mounting::picks::{PickKind, choose, score};

fn shipped() -> Catalog {
    load_catalog_or_unavailable(&default_catalog_path()).unwrap()
}

/// Total, processador e placa de vídeo de cada opção.
fn options(catalog: &Catalog, budget_cents: u128) -> Vec<(PickKind, u128, String, u32)> {
    let at = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let request = MountRequest::new(budget_cents);
    let found = search_at(catalog, &request, DEFAULT_MAX_COMBOS, at).unwrap();
    let recommended: Vec<&Candidate<'_>> = found
        .candidates
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .collect();
    choose(&recommended)
        .into_iter()
        .map(|pick| {
            (
                pick.kind,
                pick.candidate.total_cents.unwrap(),
                pick.candidate.id.clone(),
                score(&pick.candidate.selection).unwrap(),
            )
        })
        .collect()
}

#[test]
fn options_go_from_cheapest_to_best_and_each_one_is_worth_more() {
    let catalog = shipped();
    for budget in [
        280_000, 300_000, 400_000, 500_000, 600_000, 800_000, 1_200_000,
    ] {
        let options = options(&catalog, budget);
        assert_eq!(options[0].0, PickKind::Cheapest, "{budget}");
        assert!(options.len() >= 2, "{budget}: {options:?}");
        assert_eq!(options.last().unwrap().0, PickKind::Best, "{budget}");
        for pair in options.windows(2) {
            assert!(pair[1].1 > pair[0].1, "{budget}: total {options:?}");
            assert!(pair[1].3 > pair[0].3, "{budget}: nota {options:?}");
        }
        assert!(options.iter().all(|option| option.1 <= budget));
    }
}

#[test]
fn more_money_never_gives_a_worse_best_option() {
    let catalog = shipped();
    let mut previous = 0;
    for budget in (180_000..=1_300_000).step_by(20_000) {
        let best = options(&catalog, budget).last().unwrap().3;
        assert!(best >= previous, "{budget}");
        previous = best;
    }
}

#[test]
fn larger_budgets_reach_a_better_graphics_card() {
    let catalog = shipped();
    let options = options(&catalog, 800_000);
    assert!(options.last().unwrap().2.contains("gpu-pcyes-rtx4060-8gb"));
    // O mais barato fica no vídeo integrado e no cooler da caixa.
    assert!(options[0].2.contains("cpu-amd-ryzen-3-3200g"));
    assert!(!options[0].2.contains("gpu-") && !options[0].2.contains("cooler-"));
}

#[test]
fn a_cpu_with_integrated_graphics_can_still_get_a_card() {
    let options = options(&shipped(), 1_200_000);
    let best = &options.last().unwrap().2;
    assert!(best.contains("cpu-amd-ryzen-5-7600"), "{best}");
    assert!(best.contains("gpu-pcyes-rtx4060-8gb"), "{best}");
}

#[test]
fn nothing_recommended_gives_no_option() {
    assert!(options(&shipped(), 100_000).is_empty());
}

#[test]
fn every_active_part_has_a_short_name_and_every_cpu_and_gpu_a_tier() {
    for component in &shipped().components {
        let name = component.short_name.as_deref().unwrap_or("");
        assert!((1..=40).contains(&name.chars().count()), "{}", component.id);
        let ranked = matches!(
            component.component_type,
            ComponentType::Cpu | ComponentType::Gpu
        );
        assert_eq!(
            component.performance_tier.is_some(),
            ranked,
            "{}",
            component.id
        );
    }
}
