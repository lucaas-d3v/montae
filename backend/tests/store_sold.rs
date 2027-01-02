//! Modo seguro: só ofertas vendidas no Brasil pela própria loja ou por loja oficial.

mod common;

use common::{DEFAULT_PRICES, Standard, make_catalog, make_price};
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::domain::enums::{Currency, SoldBy};
use montador_backend::domain::mount::{Buying, MountRequest};
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use montador_backend::mounting::generator::{Search, materialize, search_at};

fn offer(id: &str, store: &str, cents: u64, sold_by: Option<SoldBy>) -> PriceRecord {
    let mut price = make_price(id, cents);
    price.id = format!("{id}-{store}");
    store.clone_into(&mut price.store);
    price.sold_by = sold_by;
    price
}

/// Todas as peças têm oferta da própria loja; a CPU também tem três mais baratas que não contam.
fn catalog(with_store_cpu: bool) -> Catalog {
    let (components, _) = Standard::default().parts();
    let mut prices: Vec<PriceRecord> = DEFAULT_PRICES
        .into_iter()
        .filter(|(id, _)| *id != "cpu1" && components.iter().any(|part| part.id == *id))
        .map(|(id, cents)| offer(id, "loja", cents, Some(SoldBy::Store)))
        .collect();
    prices.push(offer("cpu1", "parceiro", 50_000, Some(SoldBy::Partner)));
    prices.push(offer("cpu1", "sem-vendedor", 60_000, None));
    let mut imported = offer("cpu1", "de-fora", 40_000, Some(SoldBy::Store));
    imported.import_tax_cents = Some(8_000);
    prices.push(imported);
    if with_store_cpu {
        prices.push(offer("cpu1", "loja", 90_000, Some(SoldBy::Store)));
    }
    make_catalog(components, prices)
}

fn safe(budget: u128) -> MountRequest {
    MountRequest {
        store_sold_only: true,
        ..MountRequest::new(budget)
    }
}

fn search<'a>(catalog: &'a Catalog, request: &MountRequest) -> (Search<'a>, i64) {
    let now = parse_utc_micros(&catalog.prices[0].last_updated_iso8601).unwrap();
    (search_at(catalog, request, 0, now).unwrap(), now)
}

#[test]
fn only_the_store_itself_counts_as_safe() {
    let catalog = catalog(true);
    let now = parse_utc_micros(&catalog.prices[0].last_updated_iso8601).unwrap();
    let store = |store_sold_only| {
        let buying = Buying {
            store_sold_only,
            ..Buying::default()
        };
        catalog
            .offer_for("cpu1", Currency::Brl, buying, now)
            .unwrap()
            .store
            .as_str()
    };
    assert_eq!(store(false), "de-fora");
    assert_eq!(store(true), "loja");
}

/// Loja com selo de oficial dentro do marketplace vale como a própria loja, menos quando envia de fora.
#[test]
fn an_official_store_inside_a_marketplace_counts_as_safe() {
    let (components, _) = Standard::default().parts();
    let mut official = offer("cpu1", "oficial", 70_000, Some(SoldBy::Official));
    official.seller = Some("Loja Oficial".to_owned());
    let mut abroad = official.clone();
    abroad.id = "cpu1-oficial-de-fora".to_owned();
    abroad.price_cents = 30_000;
    abroad.import_tax_cents = Some(6_000);
    let own = offer("cpu1", "loja", 90_000, Some(SoldBy::Store));
    let partner = offer("cpu1", "parceiro", 50_000, Some(SoldBy::Partner));
    let catalog = make_catalog(components, vec![own, partner, abroad, official]);
    let now = parse_utc_micros(&catalog.prices[0].last_updated_iso8601).unwrap();
    let buying = Buying {
        store_sold_only: true,
        ..Buying::default()
    };
    let found = catalog.offer_for("cpu1", Currency::Brl, buying, now);
    assert_eq!(found.unwrap().id, "cpu1-oficial");
}

#[test]
fn the_total_and_the_details_use_the_store_offer() {
    let catalog = catalog(true);
    let request = safe(10_000_000);
    let (found, now) = search(&catalog, &request);
    let (cheap, _) = search(&catalog, &MountRequest::new(10_000_000));
    let total = found.candidates[0].total_cents.unwrap();
    assert_eq!(total, cheap.candidates[0].total_cents.unwrap() + 50_000);
    let config = materialize(&catalog, &found.candidates[0], &request, now);
    assert_eq!(config.total.unwrap().amount_cents, total);
}

#[test]
fn a_part_the_store_does_not_sell_leaves_the_search() {
    let catalog = catalog(false);
    assert!(search(&catalog, &safe(10_000_000)).0.candidates.is_empty());

    // Fixada pela pessoa, a peça fica, mas sem preço: a montagem não é recomendada nem ganha um total falso.
    let pinned = MountRequest {
        must_use_existing: vec!["cpu1".to_owned()],
        ..safe(10_000_000)
    };
    let (found, _) = search(&catalog, &pinned);
    assert!(!found.candidates.is_empty());
    assert!(found.candidates.iter().all(|c| c.total_cents.is_none()));

    // A que a pessoa já tem não depende de loja.
    let owned = MountRequest {
        owned_component_ids: vec!["cpu1".to_owned()],
        ..safe(10_000_000)
    };
    let (found, _) = search(&catalog, &owned);
    assert!(found.candidates.iter().all(|c| c.total_cents.is_some()));
    assert!(!found.candidates.is_empty());
}

#[test]
fn the_shipped_catalog_has_a_safe_build_and_it_never_costs_less() {
    let catalog = load_catalog_or_unavailable(&common::frozen_catalog_path()).unwrap();
    let at = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    let cheapest = |request: &MountRequest| {
        search_at(&catalog, request, 0, at).unwrap().candidates[0]
            .total_cents
            .unwrap()
    };
    assert!(cheapest(&safe(1_000_000)) > cheapest(&MountRequest::new(1_000_000)));
    for price in &catalog.prices {
        let note = price.note.as_deref().unwrap_or("").to_lowercase();
        if note.contains("marketplace") {
            assert_eq!(price.sold_by, Some(SoldBy::Partner), "{}", price.id);
        }
    }
}

/// Sem o nome, o site não sabe em quantos vendedores a compra se divide.
#[test]
fn every_kabum_partner_offer_names_the_seller() {
    let catalog = load_catalog_or_unavailable(&common::frozen_catalog_path()).unwrap();
    for price in &catalog.prices {
        if price.store == "KaBuM!" && price.sold_by == Some(SoldBy::Partner) {
            assert!(price.seller.is_some(), "{}", price.id);
        }
    }
    let mut own = offer("x", "loja", 100, Some(SoldBy::Store));
    own.seller = Some("Parceiro".to_owned());
    assert!(own.validate().unwrap_err().contains("seller"));
    let mut official = offer("x", "marketplace", 100, Some(SoldBy::Official));
    assert!(official.validate().unwrap_err().contains("seller"));
    official.seller = Some("Loja Oficial".to_owned());
    assert!(official.validate().is_ok());
}
