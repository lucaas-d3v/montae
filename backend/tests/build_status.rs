//! `build_status`: o que dá para fazer hoje com cada peça do catálogo.

mod common;

use std::collections::BTreeSet;

use common::{RECOMMEND, Standard, get, make_component, post_json};
use montador_backend::api::build_app;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::config::default_catalog_path;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{BuildStatus, ComponentType, Currency, RecommendationStatus};
use montador_backend::domain::kit::Kit;
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use montador_backend::mounting::generator::{DEFAULT_MAX_COMBOS, build_status, search_at};
use serde_json::json;

const NOW: &str = "2026-12-22T12:00:00Z";

fn now() -> i64 {
    parse_utc_micros(NOW).unwrap()
}

fn offer(id: &str) -> PriceRecord {
    let mut price = PriceRecord::new(id, "Loja", 10_000, Currency::Brl, NOW, "teste");
    price.in_stock = Some(true);
    price
}

/// O catálogo padrão, em que tudo combina, com uma oferta de hoje para cada peça.
fn standard() -> (Vec<Component>, Vec<PriceRecord>) {
    let (components, _) = Standard::default().parts();
    let prices = components.iter().map(|part| offer(&part.id)).collect();
    (components, prices)
}

fn catalog(components: Vec<Component>, prices: Vec<PriceRecord>, kits: Vec<Kit>) -> Catalog {
    Catalog::new(CatalogParts {
        components,
        kits,
        prices,
        ..CatalogParts::default()
    })
    .unwrap()
}

fn status(catalog: &Catalog, id: &str) -> BuildStatus {
    build_status(catalog, catalog.component_by_id(id).unwrap(), now())
}

fn kit(accepts: &[&str]) -> Kit {
    Kit {
        id: "kit".to_owned(),
        name: "Kit".to_owned(),
        component_ids: vec!["cpu1".to_owned(), "mb1".to_owned()],
        risks: accepts.iter().map(|_| "Tem um risco.".to_owned()).collect(),
        risk_summary: (!accepts.is_empty()).then(|| "aviso".to_owned()),
        accepts: accepts.iter().map(|&code| code.to_owned()).collect(),
    }
}

#[test]
fn a_part_for_sale_that_enters_a_confirmed_build_is_ready() {
    let (components, prices) = standard();
    let catalog = catalog(components, prices, Vec::new());
    for part in &catalog.components {
        assert_eq!(
            status(&catalog, &part.id),
            BuildStatus::Ready,
            "{}",
            part.id
        );
    }
}

#[test]
fn a_board_without_a_cpu_list_leaves_the_pair_unconfirmed() {
    let (mut components, mut prices) = standard();
    // Uma segunda placa, igual à primeira, só que sem a lista de processadores.
    let board = components.iter().find(|part| part.id == "mb1").unwrap();
    let unlisted = Component {
        id: "mb-sem-lista".to_owned(),
        cpu_support: Vec::new(),
        ..board.clone()
    };
    prices.push(offer(&unlisted.id));
    components.push(unlisted);
    let catalog = catalog(components, prices, Vec::new());
    assert_eq!(status(&catalog, "mb-sem-lista"), BuildStatus::Unconfirmed);
    // As outras peças não perdem nada: continuam entrando com a placa confirmada.
    assert_eq!(status(&catalog, "mb1"), BuildStatus::Ready);
    assert_eq!(status(&catalog, "cpu1"), BuildStatus::Ready);
}

#[test]
fn contradictory_specs_and_parts_outside_a_build_are_unconfirmed() {
    let (mut components, mut prices) = standard();
    let psu = components
        .iter_mut()
        .find(|part| part.id == "psu1")
        .unwrap();
    psu.spec_conflicts = vec!["duas potências".to_owned()];
    components.push(make_component("cabo", ComponentType::Other));
    prices.push(offer("cabo"));
    let catalog = catalog(components, prices, Vec::new());
    assert_eq!(status(&catalog, "psu1"), BuildStatus::Unconfirmed);
    assert_eq!(status(&catalog, "cabo"), BuildStatus::Unconfirmed);
}

#[test]
fn without_a_usable_offer_the_part_is_unavailable() {
    let (components, mut prices) = standard();
    for price in &mut prices {
        if price.component_id == "psu1" {
            price.in_stock = Some(false);
        } else if price.component_id == "case1" {
            let seen = "2026-10-01T12:00:00Z";
            *price = PriceRecord::new("case1", "Loja", 10_000, Currency::Brl, seen, "teste");
            price.in_stock = Some(true);
        }
    }
    prices.retain(|price| price.component_id != "ram1");
    let catalog = catalog(components, prices, Vec::new());
    for id in ["psu1", "case1", "ram1"] {
        assert_eq!(status(&catalog, id), BuildStatus::Unavailable, "{id}");
    }
}

#[test]
fn a_part_sold_only_in_a_kit_says_so() {
    let (components, mut prices) = standard();
    prices.retain(|price| !["cpu1", "mb1"].contains(&price.component_id.as_str()));
    prices.push(offer("kit"));
    let mut sold_out = prices.clone();
    sold_out.last_mut().unwrap().in_stock = Some(false);

    let on_sale = catalog(components.clone(), prices, vec![kit(&[])]);
    assert_eq!(status(&on_sale, "cpu1"), BuildStatus::KitOnly);
    assert_eq!(status(&on_sale, "mb1"), BuildStatus::KitOnly);
    // O resto é comprado avulso e fecha o PC com o kit.
    assert_eq!(status(&on_sale, "ram1"), BuildStatus::Ready);

    let gone = catalog(components, sold_out, vec![kit(&[])]);
    assert_eq!(status(&gone, "cpu1"), BuildStatus::Unavailable);
}

/// Kit com dado por confirmar é recomendado, com o risco escrito. Isso não confirma as peças em volta dele.
#[test]
fn a_kit_with_something_unconfirmed_never_makes_another_part_ready() {
    let (mut components, mut prices) = standard();
    let board = components.iter_mut().find(|part| part.id == "mb1").unwrap();
    board.specs = board
        .specs
        .iter()
        .filter(|(key, _)| *key != "form_factor")
        .collect();
    prices.retain(|price| !["cpu1", "mb1"].contains(&price.component_id.as_str()));
    prices.push(offer("kit"));
    let catalog = catalog(
        components,
        prices,
        vec![kit(&["missing_case_form_factor_data"])],
    );
    assert_eq!(status(&catalog, "cpu1"), BuildStatus::KitOnly);
    assert_eq!(status(&catalog, "ram1"), BuildStatus::Unconfirmed);
}

fn shipped() -> (Catalog, i64) {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let now = parse_utc_micros(catalog.updated_at.as_deref().unwrap()).unwrap();
    (catalog, now)
}

/// As avulsas de montagens recomendadas com tudo confirmado, segundo a busca do `/recommend`.
fn recommended_loose(catalog: &Catalog, pins: &[String], now: i64) -> BTreeSet<String> {
    let request = MountRequest {
        must_use_existing: pins.to_vec(),
        ..MountRequest::new(u128::MAX)
    };
    let mut ids = BTreeSet::new();
    for candidate in search_at(catalog, &request, DEFAULT_MAX_COMBOS, now)
        .unwrap()
        .candidates
    {
        if candidate.recommendation_status == RecommendationStatus::Recommended
            && candidate.kit.is_none_or(|kit| kit.accepts.is_empty())
        {
            ids.extend(
                candidate
                    .id
                    .split('|')
                    .filter(|id| candidate.kit.is_none_or(|kit| !kit.contains(id)))
                    .map(str::to_owned),
            );
        }
    }
    ids
}

#[test]
fn shipped_statuses_agree_with_the_recommendations() {
    let (catalog, now) = shipped();
    let recommended = recommended_loose(&catalog, &[], now);
    assert!(recommended.len() > 30);
    for part in &catalog.components {
        let ready = build_status(&catalog, part, now) == BuildStatus::Ready;
        if recommended.contains(&part.id) {
            assert!(ready, "{} é recomendada", part.id);
        } else {
            // Um cooler que só entra no lugar do que vem na caixa, por exemplo: só fixando a peça.
            let pinned = recommended_loose(&catalog, std::slice::from_ref(&part.id), now);
            assert_eq!(ready, pinned.contains(&part.id), "{}", part.id);
        }
    }
}

/// B19: nenhuma placa X99 avulsa tem lista de processadores. Quando uma tiver, este teste muda de propósito.
#[test]
fn shipped_loose_x99_parts_are_not_ready() {
    let (catalog, now) = shipped();
    let x99: Vec<_> = catalog
        .components
        .iter()
        .filter(|part| part.socket.as_deref() == Some("LGA2011-3"))
        .filter(|part| part.component_type != ComponentType::Cooler)
        .collect();
    assert!(x99.len() >= 4);
    for part in x99 {
        let expected = if catalog.prices_of(&part.id).next().is_some() {
            BuildStatus::Unconfirmed
        } else {
            BuildStatus::KitOnly
        };
        assert_eq!(build_status(&catalog, part, now), expected, "{}", part.id);
    }
}

#[tokio::test]
async fn the_catalog_exposes_the_status_and_builds_do_not() {
    let app = build_app(common::standard());
    let body = get(&app, "/api/v1/catalog/components").await.json();
    for part in body["components"].as_array().unwrap() {
        assert_eq!(part["build_status"], "ready", "{}", part["id"]);
    }
    let body = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000}))
        .await
        .json();
    assert_eq!(body["configs"][0]["cpu"]["build_status"], json!(null));
}
