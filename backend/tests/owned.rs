//! Peças que a pessoa já tem (`owned_component_ids`): ficam fixas na montagem, custam zero e o
//! orçamento vale só para o que falta comprar. Preço ausente, vencido ou sem estoque da peça própria
//! não bloqueia; compatibilidade, fonte e conflito de especificação continuam valendo.

mod common;

use std::collections::{BTreeSet, HashSet};

use axum::http::StatusCode;
use common::{complete_fit_data, make_catalog, make_price, with_socket, with_specs};
use montador_backend::api::app::build_app;
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::compatibility::rules::cpu_has_integrated_graphics;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{
    CompatStatus, ComponentType, Currency, FinancialStatus, Platform, PriceFreshness, PsuAdequacy,
    RecommendationStatus,
};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::PriceRecord;
use montador_backend::mounting::generator::{
    Candidate, MountOptionError, Selection, generate_at, materialize, search_at,
};
use montador_backend::mounting::ranking::RankKey;
use serde_json::json;

use ComponentType::{Case, Cooler, Cpu, Gpu, Motherboard, Psu, Ram, Storage};

// 2024-01-02T00:00:00Z: um dia após os preços sintéticos de `common::make_price` (2024-01-01).
const NOW: i64 = 1_704_153_600_000_000;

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
    let mut components = vec![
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
        with_specs("psu-fraca", Psu, &[("wattage", "150")]),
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
        ("psu-fraca", 9_000),
        ("monitor", 70_000),
    ]
    .into_iter()
    .map(|(id, cents)| make_price(id, cents))
    .collect();
    complete_fit_data(&mut components);
    (components, prices)
}

fn catalog() -> Catalog {
    let (components, prices) = parts();
    make_catalog(components, prices)
}

fn request(budget: u128) -> MountRequest {
    MountRequest::new(budget)
}

fn owned(ids: &[&str]) -> MountRequest {
    let mut request = request(10_000_000);
    request.owned_component_ids = ids.iter().map(|&id| id.to_owned()).collect();
    request
}

#[test]
fn owned_parts_are_fixed_and_the_total_drops_exactly_their_price() {
    let catalog = catalog();
    let all = [
        "cpu-a", "mb-a", "ram-b", "st-a", "gpu-b", "cooler-a", "case-a", "psu-b",
    ];
    let mut paid = request(10_000_000);
    paid.must_use_existing = all.iter().map(|&id| id.to_owned()).collect();
    let paid_result = generate_at(&catalog, &paid, 0, NOW).unwrap();
    assert_eq!(paid_result.configs.len(), 1);
    let paid_total = paid_result.configs[0].total.unwrap().amount_cents;
    assert_eq!(
        paid_total,
        90_000 + 80_000 + 35_000 + 20_000 + 120_000 + 10_000 + 15_000 + 30_000
    );
    assert!(paid_result.configs[0].owned_component_ids.is_empty());

    // As mesmas peças, marcando SSD, gabinete e fonte como já tenho.
    let mut mine = request(10_000_000);
    mine.must_use_existing = ["cpu-a", "mb-a", "ram-b", "gpu-b", "cooler-a"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    mine.owned_component_ids = ["st-a", "case-a", "psu-b"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let result = generate_at(&catalog, &mine, 0, NOW).unwrap();
    assert_eq!(result.configs.len(), 1);
    let config = &result.configs[0];
    assert_eq!(config.id, paid_result.configs[0].id);
    assert_eq!(config.storage[0].id, "st-a");
    assert_eq!(config.case.id, "case-a");
    assert_eq!(config.psu.id, "psu-b");
    assert_eq!(
        config.owned_component_ids,
        ["st-a", "case-a", "psu-b"].into_iter().collect::<Vec<_>>()
    );
    assert_eq!(
        config.total.unwrap().amount_cents,
        paid_total - (20_000 + 15_000 + 30_000)
    );
    assert_eq!(
        config.recommendation_status,
        RecommendationStatus::Recommended
    );
    assert_eq!(config.financial_status, FinancialStatus::WithinBudget);
}

#[test]
fn without_owned_the_builds_are_the_same_as_before() {
    let catalog = catalog();
    let plain = generate_at(&catalog, &request(10_000_000), 0, NOW).unwrap();
    assert!(!plain.configs.is_empty());
    for config in &plain.configs {
        assert!(config.owned_component_ids.is_empty(), "{}", config.id);
    }
}

#[test]
fn owned_part_without_price_does_not_block_a_recommendation() {
    let catalog = catalog();
    let result = generate_at(&catalog, &owned(&["st-sem-preco"]), 0, NOW).unwrap();
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.storage[0].id, "st-sem-preco");
        assert_eq!(config.owned_component_ids, ["st-sem-preco"]);
        assert!(config.total.is_some(), "{}", config.id);
        assert!(
            config.missing_price_component_ids.is_empty(),
            "{}",
            config.id
        );
        assert_eq!(config.financial_status, FinancialStatus::WithinBudget);
    }
    assert!(
        result
            .configs
            .iter()
            .any(|config| config.recommendation_status == RecommendationStatus::Recommended)
    );
}

#[test]
fn owned_part_survives_the_search_cut_as_recommendable() {
    // Com o menor limite possível, a busca precisa achar a montagem recomendada com a peça
    // própria sem preço já na primeira passagem, e não varrer o arquivo até esgotar o limite.
    let catalog = catalog();
    let found = search_at(&catalog, &owned(&["st-sem-preco"]), 1, NOW).unwrap();
    assert!(found.limit_reached);
    assert!(!found.candidates.is_empty());
    for candidate in &found.candidates {
        assert_eq!(candidate.selection.storage.id, "st-sem-preco");
        assert_eq!(
            candidate.recommendation_status,
            RecommendationStatus::Recommended
        );
        assert!(candidate.total_cents.is_some());
    }
}

fn catalog_with_storage_price(mutate: impl Fn(&mut PriceRecord)) -> Catalog {
    let (components, mut prices) = parts();
    for price in &mut prices {
        if price.component_id == "st-a" {
            mutate(price);
        }
    }
    // Janelas reais de validade: preço de 2024-01-01 é `fresh` em NOW (2024-01-02).
    Catalog::new(CatalogParts {
        components,
        prices,
        fresh_price_days: 7,
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .expect("catálogo de teste válido")
}

#[test]
fn owned_part_with_stale_unavailable_or_unknown_stock_price_still_recommends() {
    // Vencido: observado em 2023-01-01, muito além da janela de 30 dias em NOW. O instante é
    // calculado na construção do registro, então o preço inteiro é substituído.
    let stale = {
        let (components, mut prices) = parts();
        for price in &mut prices {
            if price.component_id == "st-a" {
                let mut fresh = PriceRecord::new(
                    "st-a",
                    "loja-teste",
                    20_000,
                    Currency::Brl,
                    "2023-01-01T00:00:00Z",
                    "teste",
                );
                fresh.in_stock = Some(true);
                *price = fresh;
            }
        }
        Catalog::new(CatalogParts {
            components,
            prices,
            fresh_price_days: 7,
            max_price_age_days: 30,
            ..CatalogParts::default()
        })
        .expect("catálogo de teste válido")
    };
    // Sem estoque e estoque não informado.
    let unavailable = catalog_with_storage_price(|price| price.in_stock = Some(false));
    let unknown = catalog_with_storage_price(|price| price.in_stock = None);

    for catalog in [&stale, &unavailable, &unknown] {
        // A mesma peça como `must_use_existing` seria revisão; como já tenho, recomenda.
        let mut paid = request(10_000_000);
        paid.must_use_existing = vec!["st-a".to_owned()];
        let paid_result = generate_at(catalog, &paid, 0, NOW).unwrap();
        assert!(
            paid_result
                .configs
                .iter()
                .all(|config| config.recommendation_status == RecommendationStatus::Review),
            "paga deveria ser revisão"
        );

        let result = generate_at(catalog, &owned(&["st-a"]), 0, NOW).unwrap();
        assert!(!result.configs.is_empty());
        for config in &result.configs {
            assert_eq!(config.storage[0].id, "st-a", "{}", config.id);
            assert_eq!(
                config.recommendation_status,
                RecommendationStatus::Recommended,
                "{}",
                config.id
            );
            assert!(config.stale_price_component_ids.is_empty(), "{}", config.id);
            assert!(config.unavailable_component_ids.is_empty(), "{}", config.id);
            assert!(
                config.availability_unknown_component_ids.is_empty(),
                "{}",
                config.id
            );
        }
    }
}

#[test]
fn owned_incompatibility_and_insufficient_psu_still_reject() {
    let catalog = catalog();

    // CPU própria incompatível com a placa fixada: nenhuma montagem é gerada.
    let mut incompatible = owned(&["cpu-a"]);
    incompatible.must_use_existing = vec!["mb-am4".to_owned()];
    let result = generate_at(&catalog, &incompatible, 0, NOW).unwrap();
    assert!(result.configs.is_empty());
    assert!(
        result
            .rejected
            .iter()
            .all(|rejection| rejection.reason == "incompatible")
    );

    // Fonte própria fraca demais para CPU+GPU: rejeitada como `psu_insufficient`.
    let mut weak = owned(&["psu-fraca"]);
    weak.must_use_existing = [
        "cpu-a", "gpu-a", "st-a", "ram-a", "mb-a", "cooler-a", "case-a",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let result = generate_at(&catalog, &weak, 0, NOW).unwrap();
    assert!(result.configs.is_empty());
    assert!(
        result
            .rejected
            .iter()
            .any(|rejection| rejection.reason == "psu_insufficient")
    );
}

#[test]
fn owned_spec_conflict_still_blocks_the_recommendation() {
    let (mut components, prices) = parts();
    for component in &mut components {
        if component.id == "st-a" {
            component.spec_conflicts = vec!["título diverge da ficha".to_owned()];
        }
    }
    let catalog = make_catalog(components, prices);
    let result = generate_at(&catalog, &owned(&["st-a"]), 0, NOW).unwrap();
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.spec_conflict_component_ids, ["st-a"]);
        assert_eq!(config.recommendation_status, RecommendationStatus::Review);
        // O conflito é o único motivo de preço: o total continua conhecido e sem a peça própria.
        assert!(config.total.is_some(), "{}", config.id);
    }
}

#[test]
fn owned_validation_mirrors_must_use_existing_and_rejects_overlap() {
    let catalog = catalog();
    let error = |must: &[&str], owned_ids: &[&str]| {
        let mut request = request(300_000);
        request.must_use_existing = must.iter().map(|&id| id.to_owned()).collect();
        request.owned_component_ids = owned_ids.iter().map(|&id| id.to_owned()).collect();
        generate_at(&catalog, &request, 0, NOW).expect_err("deveria falhar")
    };
    assert_eq!(
        error(&[], &["nao-existe"]),
        MountOptionError::OwnedUnknownIds(vec![(0, "nao-existe".to_owned())])
    );
    assert_eq!(
        error(&[], &["st-a", "st-a"]),
        MountOptionError::OwnedDuplicateIds(vec![(1, "st-a".to_owned())])
    );
    assert_eq!(
        error(&[], &["st-a", "st-sem-preco"]),
        MountOptionError::OwnedMoreThanOne {
            component_type: Storage,
            ids: vec!["st-a".to_owned(), "st-sem-preco".to_owned()],
        }
    );
    assert_eq!(
        error(&[], &["monitor"]),
        MountOptionError::OwnedNotABuildPart("monitor".to_owned())
    );
    assert_eq!(
        error(&["st-a"], &["st-a"]),
        MountOptionError::InBothLists(vec![(0, "st-a".to_owned())])
    );
    // Uma peça por categoria vale para as peças fixadas juntas: pagar uma CPU e ter outra não fecha.
    assert_eq!(
        error(&["cpu-a"], &["cpu-b"]),
        MountOptionError::ConflictingPins {
            component_type: Cpu,
            ids: vec!["cpu-a".to_owned(), "cpu-b".to_owned()],
        }
    );
}

struct BruteExpected {
    id: String,
    total: Option<u128>,
    recommendation: RecommendationStatus,
    owned: Vec<String>,
    compatibility: CompatStatus,
    psu: PsuAdequacy,
    financial: FinancialStatus,
}

/// Enumeração independente de todas as combinações, com total e recomendação calculados aqui,
/// sem passar pela busca. Só a avaliação por combinação (`materialize`) é compartilhada, como em
/// `search_equivalence`: o que se confere é poda, ordem, cortes e o custo zero da peça própria.
fn brute_force(catalog: &Catalog, request: &MountRequest) -> Vec<BruteExpected> {
    let by_type = |component_type: ComponentType| -> Vec<&Component> {
        catalog
            .components_of_type(component_type)
            .collect::<Vec<_>>()
    };
    let owned: HashSet<&str> = request
        .owned_component_ids
        .iter()
        .map(String::as_str)
        .collect();
    let pinned: HashSet<&str> = request
        .must_use_existing
        .iter()
        .chain(&request.owned_component_ids)
        .map(String::as_str)
        .collect();
    let mut expected = Vec::new();
    for cpu in by_type(Cpu) {
        let gpu_options: Vec<Option<&Component>> =
            if cpu_has_integrated_graphics(cpu).0 == Some(true) {
                std::iter::once(None)
                    .chain(by_type(Gpu).into_iter().map(Some))
                    .collect()
            } else {
                by_type(Gpu).into_iter().map(Some).collect()
            };
        for gpu in gpu_options {
            for board in by_type(Motherboard) {
                for ram in by_type(Ram) {
                    for storage in by_type(Storage) {
                        // O da caixa vale, salvo se a pessoa fixou outro.
                        let cooler_pinned = by_type(Cooler)
                            .iter()
                            .any(|c| pinned.contains(c.id.as_str()));
                        let coolers: Vec<Option<&Component>> =
                            if cpu.included_cooler.is_some() && !cooler_pinned {
                                vec![None]
                            } else {
                                by_type(Cooler).into_iter().map(Some).collect()
                            };
                        for cooler in coolers {
                            for case in by_type(Case) {
                                for psu in by_type(Psu) {
                                    let selection = Selection {
                                        cpu,
                                        motherboard: board,
                                        ram,
                                        storage,
                                        gpu,
                                        cooler,
                                        case,
                                        psu,
                                    };
                                    let selected: Vec<&Component> = [
                                        Some(cpu),
                                        Some(board),
                                        Some(ram),
                                        Some(storage),
                                        gpu,
                                        cooler,
                                        Some(case),
                                        Some(psu),
                                    ]
                                    .into_iter()
                                    .flatten()
                                    .collect();
                                    if !pinned.iter().all(|id| selected.iter().any(|c| c.id == *id))
                                    {
                                        continue;
                                    }
                                    let id: Vec<&str> =
                                        selected.iter().map(|c| c.id.as_str()).collect();
                                    let candidate = Candidate {
                                        id: id.join("|"),
                                        selection,
                                        kit: None,
                                        key: RankKey::new(
                                            RecommendationStatus::Review,
                                            true,
                                            PsuAdequacy::Confirmed,
                                            FinancialStatus::WithinBudget,
                                            None,
                                        ),
                                        settled: true,
                                        compatibility: CompatStatus::Confirmed,
                                        psu_adequacy: PsuAdequacy::Confirmed,
                                        financial_status: FinancialStatus::WithinBudget,
                                        recommendation_status: RecommendationStatus::Review,
                                        total_cents: None,
                                        unknown_checks: 0,
                                        has_stale_price: false,
                                        has_unavailable_offer: false,
                                        has_unknown_availability: false,
                                        has_incomparable_price: false,
                                        has_spec_conflict: false,
                                    };
                                    let config = materialize(catalog, &candidate, request, NOW);
                                    // Rejeições do motor: incompatibilidade e fonte insuficiente
                                    // nunca viram configuração.
                                    if config
                                        .checks
                                        .iter()
                                        .any(|check| check.status == CompatStatus::Incompatible)
                                        || config.psu_adequacy() == PsuAdequacy::Insufficient
                                    {
                                        continue;
                                    }
                                    // Total e critérios, calculados aqui, ignorando a peça própria.
                                    let mut total: u128 = 0;
                                    let mut total_known = true;
                                    let mut price_problem = false;
                                    for component in &selected {
                                        if owned.contains(component.id.as_str()) {
                                            continue;
                                        }
                                        match catalog.price_for(&component.id, Currency::Brl, NOW) {
                                            None => {
                                                total_known = false;
                                                price_problem = true;
                                            }
                                            Some(price) => {
                                                total += u128::from(price.price_cents);
                                                price_problem |= catalog
                                                    .price_freshness(price, NOW)
                                                    == Some(PriceFreshness::Stale)
                                                    || price.in_stock != Some(true);
                                            }
                                        }
                                    }
                                    let compatible = config
                                        .checks
                                        .iter()
                                        .all(|check| check.status == CompatStatus::Confirmed);
                                    let psu_ok = matches!(
                                        config.psu_adequacy(),
                                        PsuAdequacy::Confirmed | PsuAdequacy::AdequateByModel
                                    );
                                    let conflict = selected
                                        .iter()
                                        .any(|component| !component.spec_conflicts.is_empty());
                                    let recommended = compatible
                                        && psu_ok
                                        && total_known
                                        && total <= request.budget_cents
                                        && !price_problem
                                        && !conflict;
                                    expected.push(BruteExpected {
                                        id: config.id.clone(),
                                        total: total_known.then_some(total),
                                        recommendation: if recommended {
                                            RecommendationStatus::Recommended
                                        } else {
                                            RecommendationStatus::Review
                                        },
                                        owned: selected
                                            .iter()
                                            .filter(|c| owned.contains(c.id.as_str()))
                                            .map(|c| c.id.clone())
                                            .collect(),
                                        compatibility: config.compatibility,
                                        psu: config.psu_adequacy(),
                                        financial: config.financial_status,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    expected
}

#[test]
fn search_with_owned_matches_brute_force() {
    assert_matches_brute_force(&catalog());
}

/// Com cooler na caixa, fixar um cooler (já tenho) ainda precisa valer.
#[test]
fn search_with_a_boxed_cooler_matches_brute_force() {
    let (mut components, prices) = parts();
    let cpu = components.iter_mut().find(|c| c.id == "cpu-b").unwrap();
    cpu.included_cooler = Some(common::included_cooler(60));
    let catalog = common::make_catalog(components, prices);
    assert_matches_brute_force(&catalog);

    let found = search_at(&catalog, &owned(&["cooler-a"]), 0, NOW).unwrap();
    assert!(!found.candidates.is_empty());
    assert!(found.candidates.iter().all(|c| {
        c.selection
            .cooler
            .is_some_and(|cooler| cooler.id == "cooler-a")
    }));
}

fn assert_matches_brute_force(catalog: &Catalog) {
    for owned_ids in [
        vec!["st-sem-preco"],
        vec!["st-a", "case-a", "psu-b"],
        vec!["cpu-b"],
        vec!["cooler-a"],
    ] {
        let mut request = owned(&owned_ids);
        request.budget_cents = 400_000;
        request.must_use_existing = vec!["mb-b".to_owned()];

        let mut expected = brute_force(catalog, &request);
        expected.sort_by(|left, right| {
            RankKey::new(
                left.recommendation,
                left.compatibility == CompatStatus::Confirmed,
                left.psu,
                left.financial,
                left.total,
            )
            .cmp(&RankKey::new(
                right.recommendation,
                right.compatibility == CompatStatus::Confirmed,
                right.psu,
                right.financial,
                right.total,
            ))
            .then_with(|| left.id.cmp(&right.id))
        });

        let found = search_at(catalog, &request, 0, NOW).unwrap();
        assert!(!found.candidates.is_empty(), "{owned_ids:?}");
        assert_eq!(found.candidates.len(), expected.len(), "{owned_ids:?}");
        for (candidate, expected) in found.candidates.iter().zip(&expected) {
            assert_eq!(candidate.id, expected.id, "{owned_ids:?}");
            assert_eq!(candidate.total_cents, expected.total, "{owned_ids:?}");
            assert_eq!(
                candidate.recommendation_status, expected.recommendation,
                "{owned_ids:?}"
            );
            let config = materialize(catalog, candidate, &request, NOW);
            assert_eq!(config.owned_component_ids, expected.owned, "{owned_ids:?}");
            // A peça própria nunca aparece como problema de preço.
            for id in &expected.owned {
                assert!(!config.missing_price_component_ids.contains(&id.as_str()));
                assert!(!config.stale_price_component_ids.contains(&id.as_str()));
                assert!(!config.unavailable_component_ids.contains(&id.as_str()));
            }
        }
    }
}

#[test]
fn picks_and_ordering_use_the_total_without_owned() {
    let catalog = catalog();
    // Sem a placa de vídeo mais barata no caminho, o gabinete próprio abre orçamento para a
    // montagem completa mais barata; a ordem continua pelo total do que falta comprar.
    let mut request = owned(&["case-a"]);
    request.budget_cents = 10_000_000;
    let found = search_at(&catalog, &request, 0, NOW).unwrap();
    let recommended: Vec<&Candidate<'_>> = found
        .candidates
        .iter()
        .filter(|candidate| candidate.recommendation_status == RecommendationStatus::Recommended)
        .collect();
    assert!(!recommended.is_empty());
    let totals: Vec<u128> = recommended
        .iter()
        .map(|candidate| candidate.total_cents.unwrap())
        .collect();
    let mut sorted = totals.clone();
    sorted.sort_unstable();
    assert_eq!(totals, sorted);

    let picks = montador_backend::mounting::picks::choose(
        &recommended,
        montador_backend::domain::enums::Usage::Games,
    );
    assert!(!picks.is_empty());
    for pick in &picks {
        let config = materialize(&catalog, pick.candidate, &request, NOW);
        assert_eq!(config.case.id, "case-a");
        assert_eq!(config.owned_component_ids, ["case-a"]);
        // O gabinete custava 15_000 como peça paga: nunca entra no total de uma opção.
        let paid_total: u128 = config
            .selected_components()
            .iter()
            .filter(|component| component.id != "case-a")
            .map(|component| {
                u128::from(
                    catalog
                        .price_for(&component.id, Currency::Brl, NOW)
                        .expect("peça paga com preço")
                        .price_cents,
                )
            })
            .sum();
        assert_eq!(config.total.unwrap().amount_cents, paid_total);
    }
}

#[tokio::test]
async fn http_owned_component_ids_contract() {
    let app = build_app(catalog());
    use common::{RECOMMEND, post_json};

    // Sem o campo, a resposta não traz `owned_component_ids` em nenhuma configuração.
    let plain = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 10_000_000, "must_use_existing": ["st-sem-preco"], "must_use_existing_extra": []}),
    )
    .await;
    // Campo extra continua rejeitado; a comparação válida vem logo abaixo.
    assert_eq!(plain.status, StatusCode::UNPROCESSABLE_ENTITY);

    let plain = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 10_000_000, "must_use_existing": ["st-a"]}),
    )
    .await;
    assert_eq!(plain.status, StatusCode::OK);
    let plain_body = plain.json();
    assert!(
        plain_body["configs"][0]
            .get("owned_component_ids")
            .is_none()
    );
    let plain_total = plain_body["configs"][0]["total_price_cents"]
        .as_u64()
        .unwrap();

    // Com o campo: a peça fica fixa, some do total e é marcada na resposta.
    let mine = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 10_000_000, "owned_component_ids": ["st-a"]}),
    )
    .await;
    assert_eq!(mine.status, StatusCode::OK);
    let mine_body = mine.json();
    let first = &mine_body["configs"][0];
    assert_eq!(first["storage"][0]["id"], "st-a");
    assert_eq!(first["owned_component_ids"], json!(["st-a"]));
    for config in mine_body["configs"].as_array().unwrap() {
        assert_eq!(config["owned_component_ids"], json!(["st-a"]));
        assert_eq!(config["missing_price_component_ids"], json!([]));
    }
    for pick in mine_body["picks"].as_array().unwrap() {
        assert_eq!(pick["config"]["owned_component_ids"], json!(["st-a"]));
    }
    // A montagem completa paga correspondente é a mesma, 20_000 mais cara.
    let paid_same = mine_body["configs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|config| config["id"].as_str().unwrap().contains("st-a"))
        .expect("configuração com o SSD próprio");
    assert!(paid_same["total_price_cents"].as_u64().unwrap() < plain_total);

    // Paginação: páginas distintas, mesmo total declarado e mesma marcação.
    let page1 = post_json(
        &app,
        &format!("{RECOMMEND}?config_page=1&config_page_size=1"),
        json!({"budget_cents": 10_000_000, "owned_component_ids": ["st-a"]}),
    )
    .await;
    let page2 = post_json(
        &app,
        &format!("{RECOMMEND}?config_page=2&config_page_size=1"),
        json!({"budget_cents": 10_000_000, "owned_component_ids": ["st-a"]}),
    )
    .await;
    let page1 = page1.json();
    let page2 = page2.json();
    assert_eq!(
        page1["configs_pagination"]["total"],
        page2["configs_pagination"]["total"]
    );
    assert_ne!(
        page1["configs"][0]["id"], page2["configs"][0]["id"],
        "páginas distintas precisam trazer configurações distintas"
    );
    assert_eq!(page1["configs"][0]["owned_component_ids"], json!(["st-a"]));
    assert_eq!(page2["configs"][0]["owned_component_ids"], json!(["st-a"]));

    // `cheapest_available` mantém a peça própria e o total do que falta comprar.
    let below = post_json(
        &app,
        &format!("{RECOMMEND}?config_page_size=1&review_page_size=1"),
        json!({"budget_cents": 1, "owned_component_ids": ["cpu-a"]}),
    )
    .await;
    assert_eq!(below.status, StatusCode::OK);
    let below = below.json();
    let cheapest = &below["cheapest_available"];
    assert_eq!(cheapest["cpu"]["id"], "cpu-a");
    assert_eq!(cheapest["owned_component_ids"], json!(["cpu-a"]));
    // Soma paga da montagem mais barata com cpu-a, sem os 90_000 da CPU própria.
    let cheapest_paid = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 1, "must_use_existing": ["cpu-a"]}),
    )
    .await;
    let cheapest_paid = cheapest_paid.json();
    assert_eq!(
        cheapest["total_price_cents"].as_u64().unwrap(),
        cheapest_paid["cheapest_available"]["total_price_cents"]
            .as_u64()
            .unwrap()
            - 90_000
    );
}

#[tokio::test]
async fn http_owned_component_ids_validation() {
    let app = build_app(catalog());
    use common::{RECOMMEND, assert_error_shape, post_json};

    for payload in [
        json!({"budget_cents": 300_000, "owned_component_ids": [""]}),
        json!({"budget_cents": 300_000, "owned_component_ids": "st-a"}),
        json!({"budget_cents": 300_000, "owned_component_ids": [1]}),
        json!({"budget_cents": 300_000, "owned_component_ids": ["nao-existe"]}),
        json!({"budget_cents": 300_000, "owned_component_ids": ["st-a", "st-sem-preco"]}),
        json!({"budget_cents": 300_000, "owned_component_ids": ["monitor"]}),
        json!({"budget_cents": 300_000, "must_use_existing": ["st-a"], "owned_component_ids": ["st-a"]}),
        json!({"budget_cents": 300_000, "must_use_existing": ["cpu-a"], "owned_component_ids": ["cpu-b"]}),
    ] {
        let response = post_json(&app, RECOMMEND, payload.clone()).await;
        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{payload}"
        );
        assert_error_shape(&response.json(), "VALIDATION_ERROR");
    }

    // O erro de peça própria aponta o campo certo.
    let response = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 300_000, "owned_component_ids": ["nao-existe"]}),
    )
    .await;
    let details = response.json()["details"].as_str().unwrap().to_owned();
    assert!(details.contains("owned_component_ids"), "{details}");
    assert!(
        details.contains("Peça não encontrada no catálogo."),
        "{details}"
    );
}

#[test]
fn owned_gpu_is_fixed_even_with_integrated_graphics() {
    let catalog = catalog();
    let mut request = owned(&["gpu-a"]);
    request.must_use_existing = vec!["cpu-b".to_owned()];
    let result = generate_at(&catalog, &request, 0, NOW).unwrap();
    assert!(!result.configs.is_empty());
    for config in &result.configs {
        assert_eq!(config.gpu.unwrap().id, "gpu-a");
        assert_eq!(config.owned_component_ids, ["gpu-a"]);
    }
    let ids: BTreeSet<&str> = result
        .configs
        .iter()
        .map(|config| config.cpu.id.as_str())
        .collect();
    assert_eq!(ids.len(), 1);
}

/// Oráculo: a peça própria equivale a uma peça fixada de 1 centavo, com o orçamento 1 centavo maior
/// por peça. Confere a resposta inteira da API: opções, mínimo, ordem, páginas e contagens.
#[tokio::test]
async fn response_matches_the_same_parts_pinned_at_one_cent() {
    use common::{RECOMMEND, post_json};

    let (mut components, prices) = parts();
    for component in &mut components {
        component.performance_tier = match component.id.as_str() {
            "cpu-a" | "gpu-b" => Some(3),
            "cpu-b" | "gpu-a" => Some(6),
            _ => None,
        };
        component.performance_basis = component
            .performance_tier
            .map(|_| "classe de teste".to_owned());
    }
    let real = build_app(make_catalog(components.clone(), prices.clone()));
    let mut seen_picks = 0;
    let mut seen_cheapest = 0;
    for ids in [
        vec!["st-sem-preco"],
        vec!["gpu-a"],
        vec!["st-a", "case-a", "psu-b"],
        vec!["cpu-b", "mb-a"],
    ] {
        let mut cheap_prices: Vec<PriceRecord> = prices
            .iter()
            .filter(|price| !ids.contains(&price.component_id.as_str()))
            .cloned()
            .collect();
        cheap_prices.extend(ids.iter().map(|id| make_price(id, 1)));
        let cheap = build_app(make_catalog(components.clone(), cheap_prices));
        let offset = ids.len() as u64;
        for budget in [100_000_u64, 330_000, 430_000, 10_000_000] {
            for page in ["1", "2"] {
                let path = format!(
                    "{RECOMMEND}?config_page={page}&config_page_size=3&review_page={page}&review_page_size=3"
                );
                let mine = post_json(
                    &real,
                    &path,
                    json!({"budget_cents": budget, "owned_component_ids": ids}),
                )
                .await;
                let pinned = post_json(
                    &cheap,
                    &path,
                    json!({"budget_cents": budget + offset, "must_use_existing": ids}),
                )
                .await;
                assert_eq!(mine.status, StatusCode::OK, "{ids:?} {budget}");
                assert_eq!(pinned.status, StatusCode::OK, "{ids:?} {budget}");
                let summary = |body: &serde_json::Value, offset: u64| {
                    let config = |config: &serde_json::Value| {
                        json!([
                            config["id"],
                            config["total_price_cents"]
                                .as_u64()
                                .map(|cents| cents - offset),
                            config["recommendation_status"],
                            config["financial_status"],
                        ])
                    };
                    let list = |key: &str| -> Vec<serde_json::Value> {
                        body[key].as_array().unwrap().iter().map(config).collect()
                    };
                    let picks: Vec<_> = body["picks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|pick| json!([pick["kind"], config(&pick["config"])]))
                        .collect();
                    json!({
                        "picks": picks,
                        "cheapest": body.get("cheapest_available").filter(|v| !v.is_null()).map(config),
                        "configs": list("configs"),
                        "review": list("review_candidates"),
                        "configs_pagination": body["configs_pagination"],
                        "review_pagination": body["review_candidates_pagination"],
                    })
                };
                let actual = summary(&mine.json(), 0);
                assert_eq!(
                    actual,
                    summary(&pinned.json(), offset),
                    "{ids:?} {budget} {page}"
                );
                seen_picks = seen_picks.max(actual["picks"].as_array().unwrap().len());
                seen_cheapest += usize::from(!actual["cheapest"].is_null());
            }
        }
    }
    assert!(seen_picks > 1, "{seen_picks}");
    assert!(seen_cheapest > 0);
}
