//! As três opções em destaque (`mounting::picks`) sobre o catálogo versionado.

mod common;

use common::{RECOMMEND, post_json, without_risky_kits};
use montador_backend::api::app::build_app_with_clock;
use montador_backend::api::cors::AllowedOrigins;
use montador_backend::api::limits::SearchLimiter;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::clock::Clock;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{CompatStatus, ComponentType, RecommendationStatus, Usage};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::generator::{Candidate, DEFAULT_MAX_COMBOS, search_at};
use montador_backend::mounting::picks::{
    Pick, PickKind, cheapest, cheapest_left_out, choose, next_upgrade, score, without_risk,
};
use serde_json::json;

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
    // O mais em conta também é um PC para jogos: o de vídeo integrado, mais barato de todos, fica fora das opções.
    assert!(options.iter().all(|option| option.2.contains("gpu-")));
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
        // Até R$ 3.000, no máximo 20% ou R$ 400 a mais; acima, 25%.
        let limit = budget
            + if budget <= 300_000 {
                (budget / 5).min(40_000)
            } else {
                budget / 4
            };
        let roomy = MountRequest::new(limit);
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
            // Placa fraca com processador que já tem vídeo não é um passo à frente.
            .filter(|c| {
                gpu_level(c) != 2
                    || c.selection
                        .cpu
                        .specs
                        .get("integrated_graphics")
                        .is_none_or(|value| value != "yes")
            })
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
        assert!(chosen.total_cents.unwrap() <= limit, "{budget}");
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
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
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
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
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

/// Conta feita à parte da de `choose`: cada opção serve para o que a pessoa pediu, e o PC mais barato que cabe
/// nunca some da resposta.
#[test]
fn every_option_is_useful_and_the_cheapest_pc_is_never_hidden() {
    let catalog = shipped();
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let risks = |c: &Candidate<'_>| c.kit.map_or(0, |kit| kit.risks.len());
    let (mut left_out, mut alone) = (0, 0);
    for store_sold_only in [false, true] {
        for pay_with_pix in [false, true] {
            let request = MountRequest {
                store_sold_only,
                pay_with_pix,
                ..MountRequest::new(2_000_000)
            };
            // Uma busca só: as que cabem em cada valor são o começo desta lista.
            let found = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).unwrap();
            let all: Vec<&Candidate<'_>> = found
                .candidates
                .iter()
                .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
                .collect();
            for budget in (80_000..=1_200_000).step_by(20_000).chain([2_000_000]) {
                let fits = &all[..all.partition_point(|c| c.total_cents.unwrap() <= budget)];
                let Some(floor) = cheapest(fits) else {
                    continue;
                };
                for usage in [Usage::Games, Usage::Work] {
                    let context = format!("{store_sold_only} {pay_with_pix} {usage:?} {budget}");
                    let picks = choose(fits, usage);
                    let shown = picks.iter().any(|pick| pick.candidate.id == floor.id);
                    let rest = cheapest_left_out(fits, &picks);
                    assert_eq!(
                        rest.map(|c| &c.id),
                        (!shown).then_some(&floor.id),
                        "{context}"
                    );
                    left_out += u32::from(!shown);

                    let best = picks.last().unwrap().candidate;
                    let points = |c: &Candidate<'_>| score(&c.selection, usage).unwrap();
                    let useful = |c: &Candidate<'_>| {
                        (points(c) * 10 >= points(best) * 6 || points(best) - points(c) < 6)
                            && (usage == Usage::Work
                                || best.selection.gpu.is_none()
                                || c.selection.gpu.is_some())
                    };
                    for pick in &picks {
                        assert!(useful(pick.candidate), "{context}: {}", pick.candidate.id);
                    }
                    let outpaced = |c: &Candidate<'_>| {
                        c.selection.gpu.is_some_and(|gpu| {
                            gpu.performance_tier > c.selection.cpu.performance_tier.map(|t| t + 4)
                        })
                    };
                    let saves = |c: &Candidate<'_>| {
                        c.total_cents.unwrap() * 10 <= best.total_cents.unwrap() * 9
                    };
                    // Os mínimos de SSD e de memória (`tests/minimums.rs`) já tiram estas dos destaques.
                    let gigabytes = |part: &Component| {
                        part.specs
                            .get("capacity_gb")
                            .unwrap()
                            .parse::<u32>()
                            .unwrap()
                    };
                    let ssd = |c: &Candidate<'_>| gigabytes(c.selection.storage);
                    let little_ram = |c: &Candidate<'_>| gigabytes(c.selection.ram) < 16;
                    let level =
                        |c: &Candidate<'_>| c.selection.gpu.and_then(|g| g.performance_tier);
                    let with_16 = fits
                        .iter()
                        .filter(|c| !little_ram(c) && !outpaced(c))
                        .map(|c| level(c))
                        .max()
                        .flatten();
                    let starved = |c: &Candidate<'_>| {
                        usage == Usage::Games
                            && little_ram(c)
                            && level(c) > Some(3)
                            && level(c) <= with_16
                    };
                    // Nem a placa fraca que a pessoa não precisa comprar.
                    let real_card = fits.iter().any(|c| {
                        !outpaced(c)
                            && level(c) > Some(1)
                            && (level(c) <= Some(3) || !little_ram(c))
                    });
                    let has_video = |c: &Candidate<'_>| {
                        c.selection
                            .cpu
                            .specs
                            .get("integrated_graphics")
                            .is_some_and(|value| value == "yes")
                    };
                    let weak = |c: &Candidate<'_>| {
                        usage == Usage::Games
                            && level(c).is_some_and(|level| level <= 1)
                            && (real_card || has_video(c))
                    };
                    let first_roomy = fits.iter().position(|c| ssd(c) >= 240 && !outpaced(c));
                    let too_small = |index: usize, c: &Candidate<'_>| {
                        let plays = usage == Usage::Games && c.selection.gpu.is_some();
                        ssd(c) < 240 && first_roomy.is_some_and(|first| plays || index > first)
                    };
                    let mut others = fits
                        .iter()
                        .enumerate()
                        .filter(|(index, c)| !too_small(*index, c) && !starved(c) && !weak(c))
                        .map(|(_, c)| c)
                        .filter(|c| !outpaced(c) && saves(c) && points(c) < points(best))
                        .filter(|c| useful(c));
                    let low = &picks[0];
                    if low.kind != PickKind::Cheapest {
                        assert_eq!(picks.len(), 1, "{context}");
                        assert!(others.next().is_none(), "{context}");
                        alone += 1;
                        continue;
                    }
                    if picks.len() == 1 {
                        continue;
                    }
                    let low = low.candidate;
                    assert!(saves(low) || low.id == floor.id, "{context}");
                    // Mais avisos de risco que a melhor, só se nada com menos servir.
                    let calmer = others.find(|c| risks(c) <= risks(best));
                    assert!(
                        risks(low) <= risks(best) || calmer.is_none(),
                        "{context}: {}",
                        low.id
                    );
                    if let Some(calmer) = calmer {
                        assert!(low.total_cents <= calmer.total_cents, "{context}");
                    }
                }
            }
        }
    }
    assert!(left_out > 100 && alone > 0, "{left_out} {alone}");
}

/// O caso que motivou a regra: o kit de 2012 aparecia em destaque para quem tinha R$ 20.000.
#[test]
fn the_cheapest_pc_is_only_an_option_for_who_has_little_money() {
    let catalog = shipped();
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let cheapest_is_an_option = |budget, usage| {
        let found = search_at(
            &catalog,
            &MountRequest::new(budget),
            DEFAULT_MAX_COMBOS,
            now,
        );
        let found = found.unwrap();
        let recommended: Vec<&Candidate<'_>> = found
            .candidates
            .iter()
            .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
            .collect();
        cheapest_left_out(&recommended, &choose(&recommended, usage)).is_none()
    };
    for usage in [Usage::Games, Usage::Work] {
        assert!(cheapest_is_an_option(90_000, usage));
        for budget in [400_000, 600_000, 1_000_000, 2_000_000] {
            assert!(!cheapest_is_an_option(budget, usage), "{usage:?} {budget}");
        }
    }
}

/// A resposta traz o PC mais barato fora das opções, com o risco curto e o longo; quando ele é opção, `null`.
#[tokio::test]
async fn the_answer_carries_the_cheapest_pc_apart_from_the_options() {
    let catalog = shipped();
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let app = build_app_with_clock(
        catalog,
        AllowedOrigins::default(),
        SearchLimiter::default(),
        Clock::Fixed(now),
    );
    let rich = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000})).await;
    let rich = rich.json();
    let apart = &rich["cheapest_within_budget"];
    let total = |config: &serde_json::Value| config["total_price_cents"].as_u64().unwrap();
    for pick in rich["picks"].as_array().unwrap() {
        assert_ne!(pick["config"]["id"], apart["id"]);
        assert!(total(&pick["config"]) > total(apart));
    }
    assert_eq!(total(apart), total(&rich["configs"][0]));
    assert!(!apart["kit"]["risks"].as_array().unwrap().is_empty());
    assert!(apart["kit"]["risk_summary"].is_string());

    let tight = post_json(&app, RECOMMEND, json!({"budget_cents": 90_000})).await;
    let tight = tight.json();
    assert!(tight["cheapest_within_budget"].is_null());
    assert_eq!(tight["picks"][0]["config"]["id"], apart["id"]);
}

/// O aviso do PIX tem que mostrar exatamente a melhor opção que a pessoa vê ao trocar a forma de pagar.
#[tokio::test]
async fn the_pix_suggestion_matches_what_paying_with_pix_shows() {
    let app = build_app_with_clock(
        shipped(),
        AllowedOrigins::default(),
        SearchLimiter::default(),
        Clock::Fixed(parse_utc_micros(shipped().updated_at.as_deref().unwrap()).unwrap()),
    );
    let (mut suggested, mut silent) = (0, 0);
    for budget in (60_000..=800_000_u32).step_by(20_000) {
        let card = post_json(&app, RECOMMEND, json!({ "budget_cents": budget }))
            .await
            .json();
        let pix = post_json(
            &app,
            RECOMMEND,
            json!({ "budget_cents": budget, "pay_with_pix": true }),
        )
        .await
        .json();
        assert!(pix["pix_upgrade"].is_null(), "{budget}");
        let upgrade = &card["pix_upgrade"];
        let pix_best = pix["picks"].as_array().unwrap().last();
        if upgrade.is_null() {
            silent += 1;
            // Sem opção no cartão e com opção no PIX, calar esconderia o PC.
            assert!(
                pix_best.is_none() || !card["picks"].as_array().unwrap().is_empty(),
                "{budget}"
            );
            continue;
        }
        suggested += 1;
        assert_eq!(upgrade["config"], pix_best.unwrap()["config"], "{budget}");
        assert!(
            upgrade["config"]["total_price_cents"].as_u64().unwrap() <= u64::from(budget),
            "{budget}"
        );
        assert_eq!(
            card["picks"].as_array().unwrap().is_empty(),
            upgrade["improved"].as_array().unwrap().is_empty(),
            "{budget}"
        );
    }
    assert!(suggested >= 5 && silent >= 5, "{suggested} {silent}");
}
