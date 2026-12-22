//! Kits: peças vendidas juntas, num anúncio só.

mod common;

use common::Standard;
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::domain::enums::{Currency, RecommendationStatus};
use montador_backend::domain::kit::Kit;
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::PriceRecord;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::build::BuildConfig;
use montador_backend::mounting::generator::generate_at;

const NOW: &str = "2026-12-22T12:00:00Z";

/// O catálogo padrão, com um kit de processador e placa-mãe. `loose_cpu` diz se o processador também é
/// vendido avulso.
fn catalog(kit_cents: u64, loose_cpu: bool) -> Catalog {
    let (components, mut prices) = Standard::default().parts();
    let id_of = |kind: &str| {
        components
            .iter()
            .find(|component| component.component_type.as_str() == kind)
            .unwrap()
            .id
            .clone()
    };
    let (cpu, board) = (id_of("cpu"), id_of("motherboard"));
    for price in &mut prices {
        let mut fresh = PriceRecord::new(
            price.component_id.clone(),
            price.store.clone(),
            price.price_cents,
            Currency::Brl,
            NOW,
            "teste",
        );
        fresh.in_stock = Some(true);
        *price = fresh;
    }
    if !loose_cpu {
        prices.retain(|price| price.component_id != cpu);
    }
    let mut offer = PriceRecord::new("kit", "Loja", kit_cents, Currency::Brl, NOW, "teste");
    offer.in_stock = Some(true);
    prices.push(offer);
    Catalog::new(CatalogParts {
        components,
        kits: vec![Kit {
            id: "kit".to_owned(),
            name: "Kit".to_owned(),
            component_ids: vec![board, cpu],
        }],
        prices,
        ..CatalogParts::default()
    })
    .unwrap()
}

fn builds<'a>(catalog: &'a Catalog, request: &MountRequest) -> Vec<BuildConfig<'a>> {
    generate_at(catalog, request, 0, parse_utc_micros(NOW).unwrap())
        .unwrap()
        .configs
}

fn total(config: &BuildConfig<'_>) -> u128 {
    config.total.unwrap().amount_cents
}

#[test]
fn the_kit_is_used_only_when_it_is_cheaper() {
    let request = MountRequest::new(100_000_000);
    let expensive = catalog(90_000_000, true);
    let loose = builds(&expensive, &request);
    assert!(loose.iter().all(|config| config.kit.is_none()));

    let cheap = catalog(1, true);
    let kits = builds(&cheap, &request);
    // As mesmas montagens, sem repetir a que dá para comprar dos dois jeitos.
    assert_eq!(kits.len(), loose.len());
    for config in &kits {
        assert_eq!(config.kit.unwrap().offer.price_cents, 1);
        assert_eq!(
            config.recommendation_status,
            RecommendationStatus::Recommended
        );
        let same = loose.iter().find(|other| other.id == config.id).unwrap();
        assert!(total(config) < total(same));
    }
}

#[test]
fn a_part_sold_only_in_a_kit_enters_through_it() {
    let catalog = catalog(10_000, false);
    let configs = builds(&catalog, &MountRequest::new(100_000_000));
    assert!(!configs.is_empty());
    for config in configs {
        assert!(config.kit.is_some());
        assert!(config.missing_price_component_ids.is_empty());
    }
}

#[test]
fn an_owned_part_is_not_bought_again_in_a_kit() {
    let catalog = catalog(1, true);
    let cpu = catalog.kits[0].component_ids[1].clone();
    let request = MountRequest {
        owned_component_ids: vec![cpu],
        ..MountRequest::new(100_000_000)
    };
    let configs = builds(&catalog, &request);
    assert!(!configs.is_empty());
    assert!(configs.iter().all(|config| config.kit.is_none()));
}

#[test]
fn the_safe_mode_ignores_a_kit_from_another_seller() {
    let catalog = catalog(1, true);
    let request = MountRequest {
        store_sold_only: true,
        ..MountRequest::new(100_000_000)
    };
    assert!(
        builds(&catalog, &request)
            .iter()
            .all(|config| config.kit.is_none())
    );
}

#[test]
fn a_kit_needs_a_cpu_and_a_motherboard_once_each() {
    let (components, _) = Standard::default().parts();
    let ids: Vec<String> = components
        .iter()
        .map(|component| component.id.clone())
        .collect();
    let kit = |component_ids: Vec<String>| Kit {
        id: "kit".to_owned(),
        name: "Kit".to_owned(),
        component_ids,
    };
    assert!(kit(vec![ids[0].clone()]).validate(&components).is_err());
    assert!(
        kit(ids).validate(&components).is_err(),
        "traz fonte e gabinete"
    );
    assert!(kit(vec!["nada".to_owned()]).validate(&components).is_err());
}
