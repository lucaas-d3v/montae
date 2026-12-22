//! Correção mínima do motor autorizada em C-12 (02/11/2026): toda GPU entra na busca, e o limite de
//! combinações não decide quais peças recomendáveis são avaliadas (A-01 e A-02 da auditoria).

mod common;

use std::collections::BTreeMap;

use common::{Standard, included_cooler, make_catalog, make_price, support, with_specs};
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::compatibility::power::evaluate_psu_adequacy;
use montador_backend::compatibility::rules::{
    GpuCaseFit, check_case, check_cooler, check_cooler_case, check_cpu_motherboard, check_gpu,
    check_included_cooler_case, check_ram, cpu_has_integrated_graphics, gpu_case_fit,
};
use montador_backend::config::default_catalog_path;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{
    CompatStatus, ComponentType, CpuSupportStatus, Currency, Platform, PsuAdequacy,
    RecommendationStatus,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use montador_backend::mounting::generator::{
    CONFIRMED_LIMIT_FACTOR, DEFAULT_MAX_COMBOS, Search, search_at,
};

const NOW: &str = "2026-11-02T00:00:00Z";
const FRESH: &str = "2026-11-01T00:00:00Z";
const OLD: &str = "2026-10-01T00:00:00Z";

fn now() -> i64 {
    parse_utc_micros(NOW).unwrap()
}

fn recommended_ids(found: &Search<'_>) -> Vec<String> {
    let mut ids: Vec<String> = found
        .candidates
        .iter()
        .filter(|candidate| candidate.recommendation_status == RecommendationStatus::Recommended)
        .map(|candidate| candidate.id.clone())
        .collect();
    ids.sort();
    ids
}

/// CPU sem gráficos integrados, que exige GPU dedicada.
fn cpu_without_igpu() -> Vec<(&'static str, &'static str)> {
    vec![("power_draw_watts", "120"), ("integrated_graphics", "no")]
}

#[test]
fn every_gpu_is_considered_not_only_the_first() {
    let (mut components, mut prices) = Standard {
        cpu_specs: Some(cpu_without_igpu()),
        include_gpu: true,
        ..Standard::default()
    }
    .parts();
    // A primeira GPU do arquivo está esgotada; a segunda, em estoque.
    let position = components.iter().position(|c| c.id == "gpu1").unwrap();
    components.insert(
        position,
        with_specs(
            "gpu0-esgotada",
            ComponentType::Gpu,
            &[("interface", "PCIe 3.0 x16"), ("power_draw_watts", "50")],
        ),
    );
    let mut sold_out = make_price("gpu0-esgotada", 10_000);
    sold_out.in_stock = Some(false);
    prices.push(sold_out);
    let catalog = make_catalog(components, prices);

    let found = search_at(&catalog, &MountRequest::new(10_000_000), 0, now()).unwrap();
    let recommended = recommended_ids(&found);
    assert!(
        !recommended.is_empty(),
        "a GPU em estoque precisa ser usada"
    );
    assert!(recommended.iter().all(|id| id.contains("|gpu1|")));
    // A GPU esgotada continua avaliada, como candidata em revisão.
    assert!(found.candidates.iter().any(
        |candidate| candidate.id.contains("|gpu0-esgotada|") && candidate.has_unavailable_offer
    ));
}

#[test]
fn recommendable_parts_are_searched_before_the_limit() {
    let (mut components, prices) = Standard::default().parts();
    // Uma CPU sem preço vem antes no arquivo e consome o limite inteiro na busca antiga.
    let mut unpriced = components[0].clone();
    unpriced.id = "cpu0-sem-preco".to_owned();
    components.insert(0, unpriced);
    let catalog = make_catalog(components, prices);

    let found = search_at(&catalog, &MountRequest::new(10_000_000), 1, now()).unwrap();
    assert_eq!(recommended_ids(&found).len(), 1);
    assert!(found.candidates[0].id.starts_with("cpu1|"));
    assert!(found.limit_reached);
}

#[test]
fn the_limit_is_shared_by_both_passes() {
    let (mut components, prices) = Standard::default().parts();
    for id in ["cpu-a-sem-preco", "cpu-b-sem-preco"] {
        let mut unpriced = components[0].clone();
        unpriced.id = id.to_owned();
        components.insert(0, unpriced);
    }
    let catalog = make_catalog(components, prices);

    let found = search_at(&catalog, &MountRequest::new(10_000_000), 2, now()).unwrap();
    assert_eq!(found.candidates.len(), 2);
    assert!(found.limit_reached);
    assert_eq!(recommended_ids(&found).len(), 1);
    // Depois das recomendáveis, o restante segue a ordem do arquivo.
    assert!(
        found
            .candidates
            .iter()
            .any(|candidate| candidate.id.starts_with("cpu-b-sem-preco|"))
    );
}

#[test]
fn real_catalog_finds_every_possible_recommendation_within_the_limit() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let at = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();

    // Só peças recomendáveis podem compor uma recomendação: buscar só nelas, sem limite, dá todas.
    let recommendable = |component: &Component| {
        catalog
            .price_for(&component.id, Currency::Brl, at)
            .is_some_and(|price| price.in_stock == Some(true) && !catalog.is_price_stale(price, at))
            && component.spec_conflicts.is_empty()
    };
    let components: Vec<Component> = catalog
        .components
        .iter()
        .filter(|component| {
            recommendable(component) || catalog.kits.iter().any(|kit| kit.contains(&component.id))
        })
        .cloned()
        .collect();
    let prices: Vec<PriceRecord> = catalog
        .prices
        .iter()
        .filter(|price| {
            components.iter().any(|c| c.id == price.component_id)
                || catalog.kits.iter().any(|kit| kit.id == price.component_id)
        })
        .cloned()
        .collect();
    let reduced = Catalog::new(CatalogParts {
        components,
        kits: catalog.kits.clone(),
        prices,
        max_price_age_days: catalog.max_price_age_days,
        ..CatalogParts::default()
    })
    .unwrap();

    for budget in [300_000, 400_000, 500_000, 5_000_000] {
        let request = MountRequest::new(budget);
        let everything = search_at(&reduced, &request, 0, at).unwrap();
        let limited = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, at).unwrap();
        assert_eq!(
            recommended_ids(&limited),
            recommended_ids(&everything),
            "orçamento {budget}"
        );
    }
}

// ---- Equivalência sem limite: a busca em duas passagens visita cada prefixo uma única vez.

/// xorshift64*: determinístico e sem dependência nova.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

fn add_priced(
    rng: &mut Rng,
    components: &mut Vec<Component>,
    prices: &mut Vec<PriceRecord>,
    mut component: Component,
) {
    if rng.chance(3) {
        component.spec_conflicts = vec!["título diverge da ficha".to_owned()];
    }
    if rng.chance(95) {
        let observed = if rng.chance(95) { FRESH } else { OLD };
        let mut price = PriceRecord::new(
            &component.id,
            "loja-teste",
            (1 + rng.below(20)) * 10_000,
            Currency::Brl,
            observed,
            "teste",
        );
        price.in_stock = match rng.below(40) {
            0 | 1 => Some(false),
            2 => None,
            _ => Some(true),
        };
        prices.push(price);
    }
    components.push(component);
}

fn generated_catalog(seed: u64) -> Catalog {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut components = Vec::new();
    let mut prices = Vec::new();
    let sockets = ["AM5", "AM5", "AM5", "AM4"];
    let mut add = |rng: &mut Rng, component: Component| {
        add_priced(rng, &mut components, &mut prices, component);
    };

    for index in 0..1 + rng.below(3) {
        let mut specs = vec![("power_draw_watts", "95")];
        if rng.chance(40) {
            specs.push(("integrated_graphics", "yes"));
        }
        let socket = sockets[rng.below(4) as usize];
        // Alguns processadores trazem cooler na caixa, e nem todo gabinete o comporta.
        let boxed = rng
            .chance(30)
            .then(|| included_cooler(if rng.chance(70) { 60 } else { 150 }));
        add(
            &mut rng,
            Component {
                socket: Some(socket.to_owned()),
                platform: Platform::Unknown,
                included_cooler: boxed,
                ..with_specs(&format!("cpu{index}"), ComponentType::Cpu, &specs)
            },
        );
    }
    for index in 0..1 + rng.below(3) {
        let form = if rng.chance(70) { "ATX" } else { "Micro-ATX" };
        let socket = sockets[rng.below(4) as usize];
        add(
            &mut rng,
            Component {
                socket: Some(socket.to_owned()),
                ..with_specs(
                    &format!("mb{index}"),
                    ComponentType::Motherboard,
                    &[
                        ("ram_type", "DDR5"),
                        ("ram_slots", "4"),
                        ("form_factor", form),
                    ],
                )
            },
        );
    }
    for index in 0..1 + rng.below(2) {
        let kind = if rng.chance(90) { "DDR5" } else { "DDR4" };
        add(
            &mut rng,
            with_specs(
                &format!("ram{index}"),
                ComponentType::Ram,
                &[("ram_type", kind)],
            ),
        );
    }
    for index in 0..1 + rng.below(2) {
        add(
            &mut rng,
            with_specs(&format!("st{index}"), ComponentType::Storage, &[]),
        );
    }
    for index in 0..rng.below(3) {
        let interface = if rng.chance(92) {
            "PCIe 4.0 x16"
        } else {
            "AGP 8x"
        };
        // Uma placa sem medida, uma que cabe e uma longa demais para o gabinete menor.
        let mut specs = vec![("interface", interface), ("power_draw_watts", "150")];
        match rng.below(3) {
            0 => {}
            1 => specs.push(("length_mm", "220")),
            _ => specs.push(("length_mm", "300")),
        }
        add(
            &mut rng,
            with_specs(&format!("gpu{index}"), ComponentType::Gpu, &specs),
        );
    }
    for index in 0..1 + rng.below(2) {
        let socket = sockets[rng.below(4) as usize];
        let height = if rng.chance(75) { "100" } else { "155" };
        add(
            &mut rng,
            with_specs(
                &format!("cooler{index}"),
                ComponentType::Cooler,
                &[
                    ("socket", socket),
                    ("cooling_capacity_watts", "150"),
                    ("height_mm", height),
                ],
            ),
        );
    }
    for index in 0..1 + rng.below(2) {
        let form = if rng.chance(85) { "ATX" } else { "Mini-ITX" };
        let limit = if rng.chance(60) { "160" } else { "140" };
        let mut case_specs = vec![("form_factor", form), ("max_cooler_height_mm", limit)];
        match rng.below(3) {
            0 => {}
            1 => case_specs.push(("max_gpu_length_mm", "260")),
            _ => case_specs.push(("max_gpu_length_mm", "320")),
        }
        add(
            &mut rng,
            with_specs(&format!("case{index}"), ComponentType::Case, &case_specs),
        );
    }
    for index in 0..1 + rng.below(2) {
        let wattage = if rng.chance(85) { "650" } else { "150" };
        add(
            &mut rng,
            with_specs(
                &format!("psu{index}"),
                ComponentType::Psu,
                &[("wattage", wattage)],
            ),
        );
    }

    let cpus: Vec<String> = components
        .iter()
        .filter(|c| c.component_type == ComponentType::Cpu)
        .map(|c| c.id.clone())
        .collect();
    for board in components
        .iter_mut()
        .filter(|c| c.component_type == ComponentType::Motherboard)
    {
        for cpu in &cpus {
            let status = match rng.below(20) {
                0 => continue,
                1 => CpuSupportStatus::NotListed,
                2 => CpuSupportStatus::BetaBiosOnly,
                _ => CpuSupportStatus::Supported,
            };
            board.cpu_support.push(support(cpu, status, None));
        }
    }

    Catalog::new(CatalogParts {
        components,
        prices,
        max_price_age_days: 7,
        ..CatalogParts::default()
    })
    .unwrap()
}

/// Enumeração única, na ordem do arquivo, com todas as GPUs: a regra que a busca precisa reproduzir
/// quando não há limite. Devolve os ids gerados e as rejeições contadas por motivo.
fn reference(catalog: &Catalog) -> (Vec<String>, BTreeMap<String, u64>) {
    let of = |kind| catalog.components_of_type(kind).collect::<Vec<_>>();
    let (cpus, boards, rams, storages) = (
        of(ComponentType::Cpu),
        of(ComponentType::Motherboard),
        of(ComponentType::Ram),
        of(ComponentType::Storage),
    );
    let (gpus, coolers, cases, psus) = (
        of(ComponentType::Gpu),
        of(ComponentType::Cooler),
        of(ComponentType::Case),
        of(ComponentType::Psu),
    );
    let mut ids = Vec::new();
    let mut rejected: BTreeMap<String, u64> = BTreeMap::new();
    let mut reject = |key: String| *rejected.entry(key).or_default() += 1;
    let incompatible = |status: CompatStatus| status == CompatStatus::Incompatible;

    for cpu in &cpus {
        let gpu_options: Vec<Option<&Component>> =
            if cpu_has_integrated_graphics(cpu).0 == Some(true) {
                std::iter::once(None)
                    .chain(gpus.iter().map(|gpu| Some(*gpu)))
                    .collect()
            } else if gpus.is_empty() {
                reject("missing_required:gpu".to_owned());
                continue;
            } else {
                gpus.iter().map(|gpu| Some(*gpu)).collect()
            };
        for gpu in gpu_options {
            if let Some(gpu) = gpu {
                let check = check_gpu(Some(gpu));
                if incompatible(check.status) {
                    reject(format!("incompatible:{}", check.reason));
                    continue;
                }
            }
            for board in &boards {
                let check = check_cpu_motherboard(Some(cpu), Some(board));
                if incompatible(check.status) {
                    reject(format!("incompatible:{}", check.reason));
                    continue;
                }
                for ram in &rams {
                    let check = check_ram(Some(board), &[ram]);
                    if incompatible(check.status) {
                        reject(format!("incompatible:{}", check.reason));
                        continue;
                    }
                    for storage in &storages {
                        // O cooler da caixa dispensa a compra de outro.
                        let options: Vec<Option<&Component>> = if cpu.included_cooler.is_some() {
                            vec![None]
                        } else {
                            coolers.iter().map(|cooler| Some(*cooler)).collect()
                        };
                        for cooler in options {
                            if let Some(cooler) = cooler {
                                let check = check_cooler(Some(cpu), Some(cooler));
                                if incompatible(check.status) {
                                    reject(format!("incompatible:{}", check.reason));
                                    continue;
                                }
                            }
                            for case in &cases {
                                let check = check_case(Some(board), Some(case));
                                if incompatible(check.status) {
                                    reject(format!("incompatible:{}", check.reason));
                                    continue;
                                }
                                let check = match (&cpu.included_cooler, cooler) {
                                    (Some(boxed), None) => check_included_cooler_case(boxed, case),
                                    _ => check_cooler_case(cooler, Some(case)),
                                };
                                if incompatible(check.status) {
                                    reject(format!("incompatible:{}", check.reason));
                                    continue;
                                }
                                if let Some(gpu) = gpu
                                    && let GpuCaseFit::Checked(check) = gpu_case_fit(gpu, case)
                                    && incompatible(check.status)
                                {
                                    reject(format!("incompatible:{}", check.reason));
                                    continue;
                                }
                                for psu in &psus {
                                    let mut powered = vec![*cpu, *board, *ram, *storage];
                                    powered.extend(gpu);
                                    powered.extend(cooler);
                                    powered.push(case);
                                    let assessment = evaluate_psu_adequacy(Some(psu), &powered);
                                    if assessment.adequacy == PsuAdequacy::Insufficient {
                                        reject(format!("psu_insufficient:{}", assessment.reason));
                                        continue;
                                    }
                                    let mut parts = vec![*cpu, *board, *ram, *storage];
                                    parts.extend(gpu);
                                    parts.extend(cooler);
                                    parts.extend([*case, *psu]);
                                    ids.push(
                                        parts
                                            .iter()
                                            .map(|part| part.id.as_str())
                                            .collect::<Vec<_>>()
                                            .join("|"),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    ids.sort();
    (ids, rejected)
}

#[test]
fn unlimited_search_matches_a_single_pass_enumeration() {
    let mut recommended_somewhere = 0;
    for seed in 0..300 {
        let catalog = generated_catalog(seed);
        // Um em cada quatro orçamentos é apertado; os demais cabem qualquer montagem gerada.
        let budget = if seed % 4 == 0 { 400_000 } else { 100_000_000 };
        let found = search_at(&catalog, &MountRequest::new(budget), 0, now()).unwrap();
        let (expected_ids, expected_rejections) = reference(&catalog);

        let mut ids: Vec<String> = found.candidates.iter().map(|c| c.id.clone()).collect();
        ids.sort();
        assert_eq!(ids, expected_ids, "semente {seed}: candidatos");

        let mut rejections: BTreeMap<String, u64> = BTreeMap::new();
        for rejection in &found.rejected {
            *rejections
                .entry(format!("{}:{}", rejection.reason, rejection.detail))
                .or_default() += 1;
        }
        assert_eq!(rejections, expected_rejections, "semente {seed}: rejeições");
        assert!(!found.limit_reached);
        recommended_somewhere += usize::from(!recommended_ids(&found).is_empty());
    }
    // O gerador precisa exercitar os dois lados: catálogos com e sem recomendação.
    assert!(recommended_somewhere > 30, "{recommended_somewhere}");
    assert!(recommended_somewhere < 290, "{recommended_somewhere}");
}

/// Um catálogo cheio de peças sem compatibilidade confirmada não pode gastar o limite de combinações
/// antes de a busca chegar às que podem ser recomendadas.
#[test]
fn unconfirmed_parts_never_starve_the_recommendations() {
    let (mut components, mut prices) = Standard::default().parts();
    // Processadores sem lista de suporte, antes de todo mundo no arquivo: encaixam, mas ficam por confirmar.
    for index in 0..20 {
        let mut unlisted = components[0].clone();
        unlisted.id = format!("cpu-sem-lista-{index}");
        prices.push(PriceRecord::new(
            &unlisted.id,
            "loja-teste",
            1_000,
            Currency::Brl,
            FRESH,
            "teste",
        ));
        prices.last_mut().unwrap().in_stock = Some(true);
        components.insert(0, unlisted);
    }
    let catalog = make_catalog(components, prices);
    let found = search_at(&catalog, &MountRequest::new(10_000_000), 3, now()).unwrap();
    assert!(found.limit_reached);
    assert_eq!(found.candidates.len(), 3);
    assert_eq!(recommended_ids(&found).len(), 1);
    // Sem dinheiro para ela, a combinação confirmada continua vindo antes das incertas.
    let found = search_at(&catalog, &MountRequest::new(1), 3, now()).unwrap();
    assert!(
        found
            .candidates
            .iter()
            .any(|candidate| candidate.id.starts_with("cpu1|"))
    );
}

/// As confirmadas também têm um teto, para uma consulta não crescer sem fim com o catálogo.
#[test]
fn confirmed_builds_stop_at_their_own_limit() {
    let (mut components, mut prices) = Standard::default().parts();
    let case = components
        .iter()
        .find(|component| component.component_type == ComponentType::Case)
        .unwrap()
        .clone();
    for index in 0..9 {
        let mut other = case.clone();
        other.id = format!("gabinete-{index}");
        prices.push(PriceRecord::new(
            &other.id,
            "loja-teste",
            1_000,
            Currency::Brl,
            FRESH,
            "teste",
        ));
        prices.last_mut().unwrap().in_stock = Some(true);
        components.push(other);
    }
    let catalog = make_catalog(components, prices);
    let count = |max_combos| {
        let found = search_at(&catalog, &MountRequest::new(10_000_000), max_combos, now()).unwrap();
        (recommended_ids(&found).len() as u64, found.limit_reached)
    };
    assert_eq!(count(0), (10, false));
    assert_eq!(count(2), (2 * CONFIRMED_LIMIT_FACTOR, true));
    assert_eq!(count(10), (10, false));
}
