//! O motor não recomenda um par que a própria bancada critica (`gpu_outpaces_cpu`).

mod common;

use std::collections::HashSet;

use axum::http::StatusCode;
use common::{Standard, make_catalog, make_price, post_json, with_socket};
use montador_backend::api::app::build_app;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{
    ComponentType, FinancialStatus, Platform, RecommendationStatus, Usage,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::bench::assess;
use montador_backend::mounting::generator::{
    Candidate, DEFAULT_MAX_COMBOS, materialize, search_at,
};
use montador_backend::mounting::picks::{Pick, PickKind, choose, next_upgrade, score};
use serde_json::json;

const WEAK_CPU: &str = "cpu-amd-ryzen-3-3200g";
const STRONG_GPU: &str = "gpu-msi-rtx5060-ventus-2x-oc";

fn shipped() -> (Catalog, i64) {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let at = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    (catalog, at)
}

/// O que a bancada responde para as mesmas peças.
fn criticized(catalog: &Catalog, candidate: &Candidate<'_>) -> bool {
    let ids: Vec<String> = candidate.id.split('|').map(str::to_owned).collect();
    assess(catalog, &ids).unwrap().gpu_outpaces_cpu
}

fn recommended<'c, 'a>(candidates: &'c [Candidate<'a>]) -> Vec<&'c Candidate<'a>> {
    candidates
        .iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .collect()
}

/// As montagens de uma busca sem aperto, repartidas por orçamento, para não repetir a busca dezenas de vezes.
/// Das que só diferem em placa-mãe, cooler, gabinete ou fonte fica a mais barata: a nota é a mesma, então
/// nenhuma das outras pode ser escolhida.
struct Budgets<'a> {
    within: Vec<Candidate<'a>>,
    over: Vec<Candidate<'a>>,
}

impl<'a> Budgets<'a> {
    fn new(catalog: &'a Catalog, request: &MountRequest, at: i64) -> Self {
        let found = search_at(catalog, request, DEFAULT_MAX_COMBOS, at).unwrap();
        let mut seen = HashSet::new();
        let within: Vec<Candidate<'a>> = recommended(&found.candidates)
            .into_iter()
            .filter(|c| {
                let s = &c.selection;
                seen.insert(
                    [Some(s.cpu), Some(s.ram), Some(s.storage), s.gpu].map(|p| p.map(|p| &p.id)),
                )
            })
            .cloned()
            .collect();
        let over = within
            .iter()
            .cloned()
            .map(|candidate| Candidate {
                financial_status: FinancialStatus::OverBudget,
                ..candidate
            })
            .collect();
        Self { within, over }
    }

    fn at(&self, budget: u128) -> (Vec<&Candidate<'a>>, Vec<&Candidate<'a>>) {
        let upto = |limit| {
            self.within
                .partition_point(|c| c.total_cents.unwrap() <= limit)
        };
        let split = upto(budget);
        (
            self.within[..split].iter().collect(),
            self.over[split..upto(budget * 2)].iter().collect(),
        )
    }
}

#[test]
fn no_highlight_has_a_card_the_bench_would_criticize() {
    let (catalog, at) = shipped();
    let mut seen = 0;
    for store_sold_only in [false, true] {
        for pay_with_pix in [false, true] {
            let request = MountRequest {
                pay_with_pix,
                store_sold_only,
                ..MountRequest::new(4_000_000)
            };
            let budgets = Budgets::new(&catalog, &request, at);
            // Existem pares assim ao alcance do motor: sem eles, este teste não provaria nada.
            assert!(budgets.within.iter().any(|c| criticized(&catalog, c)));
            let mut previous = [None; 2];
            for budget in (80_000..1_200_000)
                .step_by(20_000)
                .chain((1_200_000..=4_000_000).step_by(400_000))
            {
                let (within, over) = budgets.at(budget);
                for usage in [Usage::Games, Usage::Work] {
                    let context = format!("{store_sold_only} {pay_with_pix} {usage:?} {budget}");
                    let picks = choose(&within, usage);
                    assert_eq!(picks.is_empty(), within.is_empty(), "{context}");
                    for pick in &picks {
                        let id = &pick.candidate.id;
                        assert!(!criticized(&catalog, pick.candidate), "{context}: {id}");
                    }
                    let Some(best) = picks.last() else { continue };
                    seen += 1;
                    if let Some(upgrade) = next_upgrade(best.candidate, &over, budget, usage) {
                        let id = &upgrade.candidate.id;
                        assert!(!criticized(&catalog, upgrade.candidate), "{context}: {id}");
                    }
                    assert_each_step_pays_off(&picks, usage, &context);
                    // Um orçamento maior só troca a melhor se a diferença render: a R$ 10.000 ela pagava
                    // R$ 2.972 por 2 pontos, com uma placa de vídeo pior.
                    let now = points_and_thousands(best, usage);
                    if let Some(before) = previous[usage as usize].replace(now)
                        && before != now
                    {
                        assert!(rate(before, now) > 1.0, "{context}: {before:?} {now:?}");
                    }
                }
            }
        }
    }
    assert!(seen > 400, "{seen}");
}

/// A nota e o total em milhares de reais.
fn points_and_thousands(pick: &Pick<'_, '_>, usage: Usage) -> (f64, f64) {
    (
        f64::from(score(&pick.candidate.selection, usage).unwrap()),
        pick.candidate.total_cents.unwrap() as f64 / 100_000.0,
    )
}

/// Pontos ganhos a cada R$ 1.000 a mais.
fn rate(from: (f64, f64), to: (f64, f64)) -> f64 {
    (to.0 - from.0) / (to.1 - from.1)
}

/// Ninguém paga mais de R$ 1.000 por ponto para chegar à melhor, e a equilibrada rende por real mais do que
/// o passo dela até a melhor.
fn assert_each_step_pays_off(picks: &[Pick<'_, '_>], usage: Usage, context: &str) {
    let of = |kind| {
        let pick = picks.iter().find(|pick| pick.kind == kind)?;
        Some(points_and_thousands(pick, usage))
    };
    // Uma opção só pode ser a mais em conta, quando nada rende mais, ou a melhor, quando nada mais barato serve.
    let (Some(cheapest), Some(best)) = (of(PickKind::Cheapest), of(PickKind::Best)) else {
        assert_eq!(picks.len(), 1, "{context}");
        return;
    };
    assert!(rate(cheapest, best) > 1.0, "{context}");
    if let Some(balanced) = of(PickKind::Balanced) {
        assert!(rate(cheapest, balanced) > rate(balanced, best), "{context}");
        assert!(rate(balanced, best) > 1.0, "{context}");
    }
}

/// A busca de verdade, orçamento por orçamento, nos casos que saíram errados.
#[test]
fn the_safe_mode_budgets_that_paired_a_3200g_with_an_rx_7600_are_fixed() {
    let (catalog, at) = shipped();
    for budget in [1_200_000, 1_500_000, 2_000_000] {
        let request = MountRequest {
            store_sold_only: true,
            ..MountRequest::new(budget)
        };
        let found = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, at).unwrap();
        let picks = choose(&recommended(&found.candidates), Usage::Games);
        assert!(!picks.is_empty(), "{budget}");
        for pick in picks {
            assert!(!materialize(&catalog, pick.candidate, &request, at).gpu_outpaces_cpu);
        }
    }
}

#[test]
fn a_fixed_card_gets_a_cpu_that_keeps_up_when_one_fits() {
    let (catalog, at) = shipped();
    for owned in [false, true] {
        let mut request = MountRequest::new(4_000_000);
        let pins = vec![STRONG_GPU.to_owned()];
        if owned {
            request.owned_component_ids = pins;
        } else {
            request.must_use_existing = pins;
        }
        let budgets = Budgets::new(&catalog, &request, at);
        let mut without_choice = 0;
        for budget in (100_000..=1_200_000).step_by(20_000) {
            let (within, over) = budgets.at(budget);
            let has_choice = within.iter().any(|c| !criticized(&catalog, c));
            let picks = choose(&within, Usage::Games);
            // Sem processador à altura no orçamento, o par sai mesmo assim, e a resposta avisa.
            assert_eq!(picks.is_empty(), within.is_empty(), "{budget}");
            without_choice += u32::from(!has_choice && !within.is_empty());
            for pick in &picks {
                assert_eq!(
                    !criticized(&catalog, pick.candidate),
                    has_choice,
                    "{budget}"
                );
            }
            let Some(best) = picks.last().map(|pick| pick.candidate) else {
                continue;
            };
            if let Some(upgrade) = next_upgrade(best, &over, budget, Usage::Games) {
                assert!(
                    !criticized(&catalog, upgrade.candidate)
                        || upgrade.candidate.selection.cpu.id == best.selection.cpu.id,
                    "{budget}"
                );
            }
        }
        assert!(without_choice > 0);
    }
}

#[test]
fn both_parts_fixed_still_get_options_with_the_warning() {
    let (catalog, at) = shipped();
    let pins = || vec![WEAK_CPU.to_owned(), STRONG_GPU.to_owned()];
    for (must, owned) in [(pins(), vec![]), (vec![], pins())] {
        let request = MountRequest {
            must_use_existing: must,
            owned_component_ids: owned,
            ..MountRequest::new(800_000)
        };
        let found = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, at).unwrap();
        let picks = choose(&recommended(&found.candidates), Usage::Games);
        assert!(!picks.is_empty());
        for pick in picks {
            assert!(materialize(&catalog, pick.candidate, &request, at).gpu_outpaces_cpu);
        }
    }
}

/// Uma placa de vídeo nível 10 e dois processadores: o `cpu1`, nível 3, e o `cpu2`, nível 6 e mais caro.
fn paired_catalog() -> Catalog {
    let specs = vec![("power_draw_watts", "65"), ("integrated_graphics", "no")];
    let (mut components, prices) = Standard {
        include_gpu: true,
        extra_components: vec![Component {
            platform: Platform::AmdAm5,
            ..with_socket("cpu2", ComponentType::Cpu, "AM5", &specs)
        }],
        extra_prices: vec![make_price("cpu2", 150_000)],
        cpu_specs: Some(specs),
        ..Standard::default()
    }
    .parts();
    for component in &mut components {
        component.performance_tier = match component.id.as_str() {
            "cpu1" => Some(3),
            "cpu2" => Some(6),
            "gpu1" => Some(10),
            _ => None,
        };
        component.performance_basis = component.performance_tier.map(|_| "teste".to_owned());
    }
    make_catalog(components, prices)
}

#[tokio::test]
async fn the_answer_says_when_the_card_outpaces_the_cpu() {
    let app = build_app(paired_catalog());
    let recommend = async |body| {
        let reply = post_json(&app, "/api/v1/mount/recommend", body).await;
        assert_eq!(reply.status, StatusCode::OK);
        reply.json()
    };

    // As duas entram na lista, com o aviso; o destaque é só a que combina, mesmo mais cara.
    let body = recommend(json!({"budget_cents": 1_000_000})).await;
    let flags = |list: &serde_json::Value| -> Vec<(String, bool)> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|config| {
                (
                    config["cpu"]["id"].as_str().unwrap().to_owned(),
                    config["gpu_outpaces_cpu"].as_bool().unwrap(),
                )
            })
            .collect()
    };
    assert_eq!(
        flags(&body["configs"]),
        [("cpu1".to_owned(), true), ("cpu2".to_owned(), false)]
    );
    assert_eq!(body["picks"].as_array().unwrap().len(), 1);
    assert_eq!(body["picks"][0]["config"]["cpu"]["id"], "cpu2");

    // Nada cabe: a mais barata que existe também é uma que combina.
    let body = recommend(json!({"budget_cents": 1_000})).await;
    assert_eq!(body["cheapest_available"]["cpu"]["id"], "cpu2");
    assert_eq!(body["cheapest_available"]["gpu_outpaces_cpu"], false);

    let body =
        recommend(json!({"budget_cents": 1_000_000, "owned_component_ids": ["cpu1", "gpu1"]}))
            .await;
    assert_eq!(body["picks"][0]["config"]["gpu_outpaces_cpu"], true);
}
