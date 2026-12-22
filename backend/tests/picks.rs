//! As três opções em destaque (`mounting::picks`) sobre o catálogo versionado.

mod common;

use common::without_risky_kits;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{CompatStatus, ComponentType, RecommendationStatus, Usage};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::generator::{Candidate, DEFAULT_MAX_COMBOS, search_at};
use montador_backend::mounting::picks::{
    Pick, PickKind, choose, next_upgrade, score, without_risk,
};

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
    choose(&recommended, Usage::Games)
        .into_iter()
        .map(|pick| {
            (
                pick.kind,
                pick.candidate.total_cents.unwrap(),
                pick.candidate.id.clone(),
                score(&pick.candidate.selection, Usage::Games).unwrap(),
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
    let catalog = without_risky_kits(&shipped());
    let options = options(&catalog, 800_000);
    assert!(
        options
            .last()
            .unwrap()
            .2
            .contains("gpu-msi-rtx5060-ventus-2x-oc")
    );
    // O mais barato fica no vídeo integrado e no cooler da caixa.
    assert!(options[0].2.contains("cpu-amd-ryzen-3-3200g"));
    assert!(!options[0].2.contains("gpu-") && !options[0].2.contains("cooler-"));
}

#[test]
fn a_cpu_with_integrated_graphics_can_still_get_a_card() {
    let options = options(&shipped(), 1_200_000);
    let best = &options.last().unwrap().2;
    assert!(best.contains("cpu-amd-ryzen-5-7600"), "{best}");
    assert!(best.contains("gpu-msi-rtx5060-ventus-2x-oc"), "{best}");
}

#[test]
fn nothing_recommended_gives_no_option() {
    assert!(options(&shipped(), 70_000).is_empty());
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

/// Confere a sugestão contra uma busca independente nas montagens acima do orçamento.
#[test]
fn the_next_upgrade_is_the_best_value_and_never_worse() {
    let catalog = shipped();
    let at = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let gigabytes = |component: &montador_backend::domain::component::Component| {
        component
            .specs
            .get("capacity_gb")
            .unwrap()
            .parse::<u32>()
            .unwrap()
    };
    let gpu_level = |candidate: &Candidate<'_>| {
        candidate
            .selection
            .gpu
            .map_or(0, |gpu| gpu.performance_tier.unwrap() + 1)
    };
    let mut suggested = 0;
    for budget in (180_000..=1_100_000_u128).step_by(40_000) {
        let request = MountRequest::new(budget);
        let found = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, at).unwrap();
        let (recommended, others): (Vec<_>, Vec<_>) = found
            .candidates
            .iter()
            .partition(|c| c.recommendation_status == RecommendationStatus::Recommended);
        let best = choose(&recommended, Usage::Games).last().unwrap().candidate;
        // Com orçamento de sobra, as mesmas peças seriam recomendadas: é o universo da sugestão.
        let roomy = MountRequest::new(budget + budget / 2);
        let affordable = search_at(&catalog, &roomy, DEFAULT_MAX_COMBOS, at).unwrap();
        let rate = |candidate: &Candidate<'_>| {
            let gain = i64::from(score(&candidate.selection, Usage::Games)?)
                - i64::from(score(&best.selection, Usage::Games)?);
            let extra = candidate.total_cents? as i64 - best.total_cents? as i64;
            (extra > 0 && gain >= 6).then(|| gain as f64 / extra as f64)
        };
        let keeps = |candidate: &Candidate<'_>| {
            let (new, old) = (&candidate.selection, &best.selection);
            new.cpu.performance_tier >= old.cpu.performance_tier
                && gigabytes(new.ram) >= gigabytes(old.ram)
                && gigabytes(new.storage) >= gigabytes(old.storage)
                && gpu_level(candidate) >= gpu_level(best)
        };
        let expected = affordable
            .candidates
            .iter()
            .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
            .filter(|c| c.total_cents.unwrap() > budget && keeps(c))
            .filter_map(rate)
            .filter(|rate| *rate >= 5.0 / 100_000.0)
            .fold(None, |top: Option<f64>, rate| {
                Some(top.map_or(rate, |top| top.max(rate)))
            });

        let upgrade = next_upgrade(best, &others, budget, Usage::Games);
        assert_eq!(upgrade.is_some(), expected.is_some(), "{budget}");
        let Some(upgrade) = upgrade else { continue };
        suggested += 1;
        let chosen = upgrade.candidate;
        assert!(keeps(chosen), "{budget}: {}", chosen.id);
        assert!(
            (rate(chosen).unwrap() - expected.unwrap()).abs() < 1e-12,
            "{budget}"
        );
        assert_eq!(
            chosen.total_cents.unwrap(),
            budget + upgrade.over_budget_cents
        );
        assert!(!upgrade.improved.is_empty(), "{budget}");
    }
    assert!(suggested >= 5, "{suggested}");
}

#[test]
fn a_risky_option_tells_the_cheapest_equal_without_the_risk() {
    let catalog = shipped();
    let now = parse_utc_micros("2026-12-22T18:00:00Z").unwrap();
    for budget in [90_000, 200_000, 400_000, 800_000] {
        let found = search_at(
            &catalog,
            &MountRequest::new(budget),
            DEFAULT_MAX_COMBOS,
            now,
        )
        .unwrap();
        let recommended: Vec<&Candidate<'_>> = found
            .candidates
            .iter()
            .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
            .collect();
        for pick in choose(&recommended, Usage::Games) {
            let safer = without_risk(pick.candidate, &found.candidates, Usage::Games);
            if pick.candidate.kit.is_none() {
                assert!(safer.is_none());
                continue;
            }
            let safer = safer.expect("o catálogo tem peças avulsas para todas as faixas");
            assert!(safer.kit.is_none());
            assert_eq!(safer.compatibility, CompatStatus::Confirmed);
            assert!(safer.total_cents > pick.candidate.total_cents);
            assert!(
                score(&safer.selection, Usage::Games)
                    >= score(&pick.candidate.selection, Usage::Games)
            );
        }
    }
}

#[test]
fn for_work_a_card_only_comes_with_a_cpu_that_needs_one() {
    let catalog = shipped();
    let now = parse_utc_micros("2026-12-22T18:00:00Z").unwrap();
    for budget in [200_000, 300_000, 400_000, 800_000] {
        let found = search_at(
            &catalog,
            &MountRequest::new(budget),
            DEFAULT_MAX_COMBOS,
            now,
        )
        .unwrap();
        let recommended: Vec<&Candidate<'_>> = found
            .candidates
            .iter()
            .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
            .collect();
        let work = choose(&recommended, Usage::Work);
        let games = choose(&recommended, Usage::Games);
        // O mais barato é o mesmo: o uso só muda o que conta como melhor.
        assert_eq!(work[0].candidate.id, games[0].candidate.id);
        let best = |picks: &[Pick<'_, '_>], usage| {
            score(&picks.last().unwrap().candidate.selection, usage).unwrap()
        };
        assert!(best(&work, Usage::Work) >= best(&games, Usage::Work));
        for pick in work {
            let selection = pick.candidate.selection;
            if selection.gpu.is_some() {
                assert_eq!(
                    selection.cpu.specs.get("integrated_graphics"),
                    Some("no"),
                    "{}",
                    pick.candidate.id
                );
            }
        }
    }
}

#[test]
fn a_card_far_above_the_cpu_does_not_make_the_best_pc() {
    let catalog = shipped();
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    for budget in [400_000, 500_000, 600_000, 700_000, 800_000] {
        for pay_with_pix in [false, true] {
            for store_sold_only in [false, true] {
                let request = MountRequest {
                    pay_with_pix,
                    store_sold_only,
                    ..MountRequest::new(budget)
                };
                let found = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).unwrap();
                let recommended: Vec<&Candidate<'_>> = found
                    .candidates
                    .iter()
                    .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
                    .collect();
                for pick in choose(&recommended, Usage::Games) {
                    let selection = pick.candidate.selection;
                    if let Some(gpu) = selection.gpu {
                        let (gpu, cpu) = (
                            gpu.performance_tier.unwrap(),
                            selection.cpu.performance_tier.unwrap(),
                        );
                        assert!(gpu <= cpu + 4, "{budget}: {}", pick.candidate.id);
                    }
                }
            }
        }
    }
}

#[test]
fn the_part_of_the_card_the_cpu_holds_back_scores_nothing() {
    let catalog = shipped();
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let found = search_at(
        &catalog,
        &MountRequest::new(800_000),
        DEFAULT_MAX_COMBOS,
        now,
    )
    .unwrap();
    let points = |cpu: &str, gpu: &str| {
        found
            .candidates
            .iter()
            .find(|c| {
                c.selection.cpu.id == cpu
                    && c.selection.gpu.is_some_and(|part| part.id == gpu)
                    && c.selection.ram.id == "ram-synex-sx-fr4r-16-3200-bk-c22"
                    && c.selection.storage.id == "ssd-hawking-hkpsa-480"
            })
            .and_then(|c| score(&c.selection, Usage::Games))
            .unwrap()
    };
    // 3200G (3) segura a RTX 5060 (10) em 7; o Ryzen 5 5500 (6) aproveita a placa inteira.
    assert_eq!(
        points("cpu-amd-ryzen-3-3200g", "gpu-msi-rtx5060-ventus-2x-oc"),
        7 * 6 + 3 * 2 + 20
    );
    assert_eq!(
        points("cpu-amd-ryzen-5-5500", "gpu-msi-rtx5060-ventus-2x-oc"),
        10 * 6 + 6 * 2 + 20
    );
}
