//! A busca compacta e a materialização com as regras originais precisam concordar em cada campo,
//! inclusive na ordem. Cobre o catálogo real e catálogos sintéticos com todos os estados.

mod common;

use std::collections::BTreeMap;

use common::{Standard, make_price_in, standard, with_socket, with_specs};
use montador_backend::api::recommend::review_reasons;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{ComponentType, Currency, Platform, PsuAdequacy};
use montador_backend::domain::mount::MountRequest;
use montador_backend::mounting::build::BuildConfig;
use montador_backend::mounting::generator::{materialize, search_at};
use montador_backend::mounting::ranking::rank_configs;

const NOW: i64 = 1_797_811_200_000_000; // 2026-12-21T00:00:00Z

fn assert_equivalent(catalog: &Catalog, request: &MountRequest, max_combos: u64) -> usize {
    let found = search_at(catalog, request, max_combos, NOW).unwrap();
    let mut configs: Vec<BuildConfig<'_>> = found
        .candidates
        .iter()
        .map(|candidate| materialize(catalog, candidate, request, NOW))
        .collect();
    for (candidate, config) in found.candidates.iter().zip(&configs) {
        assert_eq!(candidate.id, config.id);
        assert_eq!(
            candidate.compatibility, config.compatibility,
            "{}",
            config.id
        );
        assert_eq!(
            candidate.psu_adequacy,
            config.psu_adequacy(),
            "{}",
            config.id
        );
        assert_eq!(
            candidate.financial_status, config.financial_status,
            "{}",
            config.id
        );
        assert_eq!(
            candidate.recommendation_status, config.recommendation_status,
            "{}",
            config.id
        );
        assert_eq!(
            candidate.total_cents,
            config.total.map(|t| t.amount_cents),
            "{}",
            config.id
        );
        assert_eq!(
            candidate.has_stale_price,
            !config.stale_price_component_ids.is_empty()
        );
        assert_eq!(
            candidate.has_unavailable_offer,
            !config.unavailable_component_ids.is_empty()
        );
        assert_eq!(
            candidate.has_unknown_availability,
            !config.availability_unknown_component_ids.is_empty()
        );
        assert_eq!(
            candidate.has_incomparable_price,
            !config.incomparable_price_component_ids.is_empty()
        );
        assert_eq!(
            candidate.has_spec_conflict,
            !config.spec_conflict_component_ids.is_empty()
        );
        assert_ne!(config.psu_adequacy(), PsuAdequacy::Insufficient);

        let mut fast = BTreeMap::new();
        candidate.count_review_codes(&mut fast);
        let mut slow: BTreeMap<&str, u64> = BTreeMap::new();
        for reason in review_reasons(config) {
            *slow.entry(reason.code).or_default() += 1;
        }
        assert_eq!(fast, slow, "{}", config.id);
    }
    // A ordem da busca é a do ranking original sobre as configurações completas.
    let order: Vec<String> = configs.iter().map(|c| c.id.clone()).collect();
    rank_configs(&mut configs);
    let ranked: Vec<String> = configs.iter().map(|c| c.id.clone()).collect();
    assert_eq!(order, ranked);
    found.candidates.len()
}

fn requests() -> Vec<MountRequest> {
    let mut list = vec![
        MountRequest::new(0),
        MountRequest::new(280_000),
        MountRequest::new(u128::MAX),
    ];
    for currency in [Currency::Usd, Currency::Eur] {
        let mut request = MountRequest::new(1_000_000);
        request.currency = currency;
        list.push(request);
    }
    list
}

#[test]
fn real_catalog_paths_agree() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let mut request = MountRequest::new(300_000);
    assert!(assert_equivalent(&catalog, &request, 5_000) > 3_000);
    request.budget_cents = 100_000;
    assert_equivalent(&catalog, &request, 5_000);
}

#[test]
fn real_catalog_full_search_is_the_same_as_full_materialization_order() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    // O catálogo ativo gera todas as suas combinações abaixo do limite de 50.000.
    let count = assert_equivalent(&catalog, &MountRequest::new(500_000), 50_000);
    assert!(count > 25_000, "{count}");
}

fn varied_catalog() -> Catalog {
    let am5 = |id, specs: &[(&str, &str)]| montador_backend::domain::component::Component {
        platform: Platform::AmdAm5,
        ..with_socket(id, ComponentType::Cpu, "AM5", specs)
    };
    let mut standard = Standard {
        include_gpu: true,
        extra_components: vec![
            am5(
                "cpu-sem-igpu",
                &[("tdp_watts", "105"), ("integrated_graphics", "no")],
            ),
            am5("cpu-sem-tdp", &[("integrated_graphics", "N/A")]),
            with_specs(
                "cpu-sem-socket",
                ComponentType::Cpu,
                &[("tdp_watts", "65"), ("graphics", "talvez")],
            ),
            am5(
                "cpu-enorme",
                &[("tdp_watts", "900"), ("integrated_graphics", "yes")],
            ),
            montador_backend::domain::component::Component {
                included_cooler: Some(common::included_cooler(60)),
                ..am5(
                    "cpu-com-cooler",
                    &[("tdp_watts", "65"), ("integrated_graphics", "yes")],
                )
            },
            with_specs("ram-sem-tipo", ComponentType::Ram, &[]),
            with_specs(
                "ram-ecc",
                ComponentType::Ram,
                &[("type", "DDR5"), ("ecc_type", "RDIMM")],
            ),
            with_specs("ram-ddr4", ComponentType::Ram, &[("ram_type", "DDR4")]),
            with_specs(
                "st-sem-preco",
                ComponentType::Storage,
                &[("power_draw_watts", "4")],
            ),
            with_specs("psu-sem", ComponentType::Psu, &[]),
            with_specs(
                "psu-invalida",
                ComponentType::Psu,
                &[("power_watts", "muito")],
            ),
            with_specs("psu-fraca", ComponentType::Psu, &[("wattage", "150")]),
            with_specs("psu-usd", ComponentType::Psu, &[("watts", "800")]),
            with_specs("cooler-sem", ComponentType::Cooler, &[]),
            with_socket("cooler-am4", ComponentType::Cooler, "AM4", &[]),
            with_socket(
                "cooler-fraco",
                ComponentType::Cooler,
                "AM5",
                &[("cooling_capacity_watts", "90")],
            ),
            with_specs("case-sem", ComponentType::Case, &[]),
            with_specs(
                "case-itx",
                ComponentType::Case,
                &[("form_factor", "Mini-ITX")],
            ),
        ],
        extra_prices: vec![
            make_price_in("psu-usd", 1_000, Currency::Usd),
            make_price_in("cpu-sem-igpu", 90_000, Currency::Brl),
            make_price_in("cpu-sem-igpu", 90_000, Currency::Eur),
            make_price_in("ram-ecc", 1, Currency::Brl),
        ],
        ..Standard::default()
    };
    standard.gpu_specs = Some(vec![("tdp_watts", "75")]);
    let (mut components, prices) = standard.parts();
    components[1].spec_conflicts = vec!["título diverge".to_owned()];
    common::make_catalog(components, prices)
}

#[test]
fn varied_catalog_paths_agree_in_every_state() {
    let catalog = varied_catalog();
    let mut seen_psu = std::collections::BTreeSet::new();
    for request in requests() {
        assert!(assert_equivalent(&catalog, &request, 0) > 0);
        for candidate in search_at(&catalog, &request, 0, NOW).unwrap().candidates {
            seen_psu.insert(candidate.psu_adequacy.as_str());
        }
    }
    assert!(seen_psu.contains("unknown") && seen_psu.contains("adequate_by_model"));
}

#[test]
fn psu_rejections_keep_the_original_text_and_count() {
    let catalog = varied_catalog();
    let found = search_at(&catalog, &MountRequest::new(1), 0, NOW).unwrap();
    let insufficient: Vec<_> = found
        .rejected
        .iter()
        .filter(|r| r.reason == "psu_insufficient")
        .collect();
    assert!(!insufficient.is_empty());
    assert!(insufficient.iter().all(|r| r.detail.contains("headroom")));
}

#[test]
fn search_limit_counts_the_same_combinations() {
    let catalog = standard();
    let found = search_at(&catalog, &MountRequest::new(1), 1, NOW).unwrap();
    assert_eq!(found.candidates.len(), 1);
    assert!(!found.limit_reached);
}

#[test]
fn owned_parts_agree_between_search_and_materialization() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let pick = |component_type: montador_backend::domain::enums::ComponentType| {
        catalog
            .components_of_type(component_type)
            .next()
            .map(|component| component.id.clone())
            .expect("catálogo real com a peça")
    };
    let mut request = MountRequest::new(10_000_000);
    request.owned_component_ids = vec![
        pick(montador_backend::domain::enums::ComponentType::Storage),
        pick(montador_backend::domain::enums::ComponentType::Case),
        pick(montador_backend::domain::enums::ComponentType::Psu),
    ];
    request.must_use_existing = vec![pick(montador_backend::domain::enums::ComponentType::Cpu)];
    assert!(assert_equivalent(&catalog, &request, 50_000) > 0);
    // Com limite apertado, a peça própria sem preço continua recomendável na primeira passagem.
    assert_equivalent(&catalog, &request, 1);
}

#[test]
fn availability_states_agree() {
    let (components, mut prices) = Standard::default().parts();
    prices[0].in_stock = Some(false);
    prices[1].in_stock = None;
    let catalog = common::make_catalog(components, prices);
    for request in requests() {
        assert_equivalent(&catalog, &request, 0);
    }
}
