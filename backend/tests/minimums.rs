//! Os destaques têm SSD e memória que dá para usar (`docs/DESEMPENHO.md`, "O mínimo de SSD e memória").

use std::collections::HashSet;

use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{FinancialStatus, RecommendationStatus, Usage};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::generator::{Candidate, DEFAULT_MAX_COMBOS, search_at};
use montador_backend::mounting::picks::{PickKind, cheapest_left_out, choose, next_upgrade, score};

const SMALL_SSD: &str = "ssd-s3-plus-s3ssdc120";
const SMALL_RAM: &str = "ram-kingston-kvr32n22s8-8";
const CARD: &str = "gpu-vinik-rx580-8gb";

fn shipped() -> (Catalog, i64) {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let at = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    (catalog, at)
}

fn gigabytes(component: &Component) -> u32 {
    component.specs.get("capacity_gb").unwrap().parse().unwrap()
}

fn ssd(candidate: &Candidate<'_>) -> u32 {
    gigabytes(candidate.selection.storage)
}

fn gpu_level(candidate: &Candidate<'_>) -> u8 {
    let gpu = candidate.selection.gpu;
    gpu.map_or(0, |gpu| gpu.performance_tier.unwrap())
}

/// Mais de quatro níveis acima do processador (`docs/DESEMPENHO.md`).
fn gpu_outpaces(candidate: &Candidate<'_>) -> bool {
    gpu_level(candidate) > candidate.selection.cpu.performance_tier.unwrap() + 4
}

/// As montagens recomendadas, da mais barata para a mais cara. Das que só diferem em placa-mãe, cooler, gabinete ou
/// fonte fica a mais barata: a nota é a mesma, então nenhuma das outras seria escolhida.
fn affordable<'a>(catalog: &'a Catalog, request: &MountRequest, at: i64) -> Vec<Candidate<'a>> {
    let mut seen = HashSet::new();
    search_at(catalog, request, DEFAULT_MAX_COMBOS, at)
        .unwrap()
        .candidates
        .into_iter()
        .filter(|c| c.recommendation_status == RecommendationStatus::Recommended)
        .filter(|c| {
            let s = &c.selection;
            seen.insert(
                [Some(s.cpu), Some(s.ram), Some(s.storage), s.gpu].map(|p| p.map(|p| &p.id)),
            )
        })
        .collect()
}

fn within<'c, 'a>(all: &'c [Candidate<'a>], budget: u128) -> Vec<&'c Candidate<'a>> {
    all.iter()
        .take_while(|c| c.total_cents.unwrap() <= budget)
        .collect()
}

#[test]
fn highlights_have_enough_storage_and_memory_in_every_budget() {
    let (catalog, at) = shipped();
    for store_sold_only in [false, true] {
        for pay_with_pix in [false, true] {
            let request = MountRequest {
                pay_with_pix,
                store_sold_only,
                ..MountRequest::new(1_500_000)
            };
            let all = affordable(&catalog, &request, at);
            let over: Vec<Candidate<'_>> = all
                .iter()
                .cloned()
                .map(|c| Candidate {
                    financial_status: FinancialStatus::OverBudget,
                    ..c
                })
                .collect();
            let mut with_card = 0;
            for budget in (70_000..=1_500_000).step_by(5_000) {
                let options = within(&all, budget);
                let first_with_minimum = options.iter().find(|c| ssd(c) >= 240);
                for usage in [Usage::Games, Usage::Work] {
                    let context = format!("{store_sold_only} {pay_with_pix} {usage:?} {budget}");
                    let picks = choose(&options, usage);
                    // O mínimo nunca deixa uma faixa sem opção.
                    assert_eq!(picks.is_empty(), options.is_empty(), "{context}");
                    for pick in &picks {
                        let pc = pick.candidate;
                        let context = format!("{context}: {}", pc.id);
                        let Some(minimum) = first_with_minimum else {
                            continue;
                        };
                        // Quem fica com menos de 240 GB é só o mais barato de todos, e nunca um PC de jogos com placa.
                        if ssd(pc) < 240 {
                            assert_eq!(pick.kind, PickKind::Cheapest, "{context}");
                            assert!(pc.total_cents < minimum.total_cents, "{context}");
                            assert!(usage == Usage::Work || gpu_level(pc) == 0, "{context}");
                        }
                        if usage == Usage::Games && gpu_level(pc) > 0 {
                            with_card += 1;
                            assert!(ssd(pc) >= 240, "{context}");
                            // Placa que mal passa do vídeo integrado não acompanha processador que já tem vídeo.
                            let has_video = pc
                                .selection
                                .cpu
                                .specs
                                .get("integrated_graphics")
                                .is_some_and(|v| v == "yes");
                            assert!(gpu_level(pc) > 1 || !has_video, "{context}");
                            // E não toma o lugar de uma placa de verdade com a memória que ela pede.
                            let real_card = options.iter().any(|c| {
                                gpu_level(c) > 1
                                    && !gpu_outpaces(c)
                                    && (gpu_level(c) < 4 || gigabytes(c.selection.ram) >= 16)
                            });
                            assert!(gpu_level(pc) > 1 || !real_card, "{context}");
                            // Da classe 4 em diante, a placa engasga com 8 GB de RAM: só fica quem não alcança uma igual com 16 GB.
                            let same_card_with_16 = options.iter().any(|c| {
                                gpu_level(c) >= gpu_level(pc)
                                    && gigabytes(c.selection.ram) >= 16
                                    && !gpu_outpaces(c)
                            });
                            assert!(
                                gpu_level(pc) < 4
                                    || gigabytes(pc.selection.ram) >= 16
                                    || !same_card_with_16,
                                "{context}"
                            );
                        }
                    }
                    let Some(best) = picks.last() else { continue };
                    let above: Vec<&Candidate<'_>> = over[options.len()..].iter().collect();
                    if let Some(next) = next_upgrade(best.candidate, &above, budget, usage) {
                        assert!(ssd(next.candidate) >= 240, "{context}");
                    }
                }
            }
            assert!(with_card > 100, "{with_card}");
        }
    }
}

/// O SSD de 120 GB continua no catálogo e no PC mais barato: tirá-lo dali encareceria a menor faixa.
#[test]
fn the_lowest_budgets_keep_the_small_ssd() {
    let (catalog, at) = shipped();
    let all = affordable(&catalog, &MountRequest::new(300_000), at);
    let first = all[0].total_cents.unwrap();
    assert_eq!(ssd(&all[0]), 120);
    for budget in [first, 300_000] {
        let options = within(&all, budget);
        for usage in [Usage::Games, Usage::Work] {
            let picks = choose(&options, usage);
            // Com mais dinheiro ele deixa de ser opção, mas a resposta ainda diz que existe.
            let floor = cheapest_left_out(&options, &picks).unwrap_or(picks[0].candidate);
            assert_eq!(floor.id, all[0].id);
            assert!(budget > first || picks[0].candidate.id == all[0].id);
        }
    }
}

#[test]
fn a_small_part_the_person_fixed_is_respected() {
    let (catalog, at) = shipped();
    // Com o SSD de 120 GB já em casa, a placa de vídeo continua valendo.
    let request = MountRequest {
        owned_component_ids: vec![SMALL_SSD.to_owned()],
        ..MountRequest::new(400_000)
    };
    let all = affordable(&catalog, &request, at);
    let best = choose(&within(&all, 400_000), Usage::Games);
    assert!(gpu_level(best.last().unwrap().candidate) > 0);

    // Com 8 GB já em casa e dinheiro de sobra, ainda vem uma placa melhor que a RX 580.
    let request = MountRequest {
        owned_component_ids: vec![SMALL_RAM.to_owned()],
        ..MountRequest::new(800_000)
    };
    let all = affordable(&catalog, &request, at);
    let best = choose(&within(&all, 800_000), Usage::Games);
    assert!(gpu_level(best.last().unwrap().candidate) >= 7);
}

/// Com a placa fixada, um orçamento em que só cabe o SSD de 120 GB ainda tem resposta.
#[test]
fn a_fixed_card_with_no_room_for_a_bigger_ssd_still_gets_a_pc() {
    let (catalog, at) = shipped();
    let request = MountRequest {
        must_use_existing: vec![CARD.to_owned()],
        ..MountRequest::new(400_000)
    };
    let all = affordable(&catalog, &request, at);
    let first = all[0].total_cents.unwrap();
    let ssd_at = |budget| {
        let picks = choose(&within(&all, budget), Usage::Games);
        picks
            .iter()
            .map(|pick| ssd(pick.candidate))
            .collect::<Vec<_>>()
    };
    assert_eq!(ssd_at(first), [120]);
    assert!(ssd_at(400_000).iter().all(|&gb| gb >= 240));
}

#[test]
fn eight_gigabytes_of_ram_hold_back_a_current_card() {
    let (catalog, at) = shipped();
    let all = affordable(&catalog, &MountRequest::new(800_000), at);
    let points = |gpu: &str, ram: u32| {
        let pc = all.iter().find(|c| {
            c.selection.cpu.id == "cpu-amd-ryzen-5-5500"
                && c.selection.gpu.is_some_and(|part| part.id == gpu)
                && gigabytes(c.selection.ram) == ram
                && ssd(c) == 480
        });
        score(&pc.unwrap().selection, Usage::Games).unwrap()
    };
    // Com 8 GB, o que passa de 3 vale metade: a RTX 4060 (9) vale 6; a RX 580 2048SP (3) vale o mesmo com 8 ou 16.
    assert_eq!(points("gpu-pcyes-rtx4060-8gb", 8), 6 * 6 + 6 * 2 + 8);
    assert_eq!(points("gpu-pcyes-rtx4060-8gb", 16), 9 * 6 + 6 * 2 + 20);
    assert_eq!(points(CARD, 8), 3 * 6 + 6 * 2 + 8);
}
