//! Dois pentes de memória iguais, do mesmo anúncio.

mod common;

use common::{Standard, make_catalog, with_specs};
use montador_backend::catalog::loader::{load_catalog, load_catalog_or_unavailable};
use montador_backend::compatibility::rules::check_ram;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{CompatStatus, ComponentType};

fn stick() -> Component {
    with_specs(
        "ram1",
        ComponentType::Ram,
        &[("ram_type", "DDR4"), ("capacity_gb", "8")],
    )
}

fn board(slots: Option<&str>) -> Component {
    let mut specs = vec![("ram_type", "DDR4")];
    specs.extend(slots.map(|slots| ("ram_slots", slots)));
    with_specs("mb1", ComponentType::Motherboard, &specs)
}

#[test]
fn a_pair_doubles_the_capacity_and_keeps_the_rest() {
    let pair = Component::pair("ram1-x2", &stick()).unwrap();
    assert_eq!(pair.specs.get("capacity_gb"), Some("16"));
    assert_eq!(pair.specs.get("modules"), Some("2"));
    assert_eq!(pair.specs.get("ram_type"), Some("DDR4"));
    assert_eq!(pair.pair_of.as_deref(), Some("ram1"));
    assert!(pair.display_name().starts_with("2x "));

    assert!(Component::pair("x", &pair).is_err(), "par de par");
    assert!(
        Component::pair("x", &board(None)).is_err(),
        "outra categoria"
    );
    let unknown = with_specs("ram2", ComponentType::Ram, &[("ram_type", "DDR4")]);
    assert!(Component::pair("x", &unknown).is_err(), "sem capacidade");
}

#[test]
fn a_pair_needs_two_known_slots() {
    let pair = Component::pair("ram1-x2", &stick()).unwrap();
    let status = |board: &Component, ram: &Component| check_ram(Some(board), &[ram]).status;
    assert_eq!(status(&board(Some("2")), &pair), CompatStatus::Confirmed);
    assert_eq!(status(&board(Some("1")), &pair), CompatStatus::Incompatible);
    // Sem saber quantos encaixes há, dois pentes não são confirmados; um continua sendo.
    assert_eq!(status(&board(None), &pair), CompatStatus::Unknown);
    assert_eq!(status(&board(None), &stick()), CompatStatus::Confirmed);
}

#[test]
fn the_shipped_pairs_cost_twice_the_same_listing() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let pairs: Vec<_> = catalog
        .components
        .iter()
        .filter(|component| component.pair_of.is_some())
        .collect();
    assert!(!pairs.is_empty());
    for pair in pairs {
        let single = pair.pair_of.as_deref().unwrap();
        let both: Vec<_> = catalog.prices_of(&pair.id).collect();
        assert_eq!(both.len(), catalog.prices_of(single).count());
        for price in both {
            let one = catalog
                .price_by_id(price.id.strip_suffix("-x2").unwrap())
                .unwrap();
            assert_eq!(one.component_id, single);
            assert_eq!(price.price_cents, one.price_cents * 2);
            assert_eq!(price.pix_price_cents, one.pix_price_cents.map(|c| c * 2));
            assert_eq!((&price.url, price.in_stock), (&one.url, one.in_stock));
            assert_eq!(price.observed_utc_micros(), one.observed_utc_micros());
            assert_eq!(price.sold_by, one.sold_by);
        }
    }
}

fn load(components: &str, prices: &str) -> Result<montador_backend::catalog::Catalog, String> {
    let dir = std::env::temp_dir().join(format!("montae-pares-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{:x}.json", components.len() * 1000 + prices.len()));
    std::fs::write(
        &path,
        format!(
            r#"{{"format_version":2,"updated_at":"2026-12-22T00:00:00Z","components":[{components}],"prices":[{prices}]}}"#
        ),
    )
    .unwrap();
    load_catalog(&path).map_err(|error| format!("{error:?}"))
}

const RAM: &str =
    r#"{"id":"ram1","component_type":"ram","name":"Pente","specs":{"capacity_gb":"8"}}"#;
const PAIR: &str = r#"{"id":"ram1-x2","pair_of":"ram1"}"#;

#[test]
fn an_imported_offer_never_becomes_twice_the_price() {
    // Acima de US$ 50 o imposto muda: dois juntos não custam o dobro de um.
    let price = |id: &str, tax: &str| {
        format!(
            r#"{{"id":"{id}","component_id":"ram1","store":"Loja {id}","price_cents":30000,{tax}"currency":"BRL","observed_at":"2026-12-21T00:00:00Z","source":"teste"}}"#
        )
    };
    let prices = [
        price("nacional", ""),
        price("importada", r#""import_tax_cents":6000,"#),
    ]
    .join(",");
    let catalog = load(&format!("{RAM},{PAIR}"), &prices).unwrap();
    let ids: Vec<_> = catalog
        .prices_of("ram1-x2")
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(ids, ["nacional-x2"]);
}

#[test]
fn a_bad_pair_is_refused() {
    for (components, expected) in [
        (format!("{PAIR},{RAM}"), "listed before"),
        (format!("{RAM},{PAIR},{PAIR}"), "duplicates"),
        (
            format!(r#"{RAM},{{"id":"ram1-x2","pair_of":"ram1","name":"Outro"}}"#),
            "unknown key",
        ),
    ] {
        let error = load(&components, "").unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_pair_works_as_any_other_part_in_the_search() {
    let (mut components, mut prices) = Standard::default().parts();
    let single = components
        .iter()
        .position(|component| component.component_type == ComponentType::Ram)
        .unwrap();
    components[single].specs = [("ram_type", "DDR4"), ("capacity_gb", "8")]
        .into_iter()
        .chain(
            components[single]
                .specs
                .iter()
                .filter(|(key, _)| *key == "ram_type"),
        )
        .collect();
    let pair = Component::pair("dois-pentes", &components[single]).unwrap();
    let mut price = prices
        .iter()
        .find(|price| price.component_id == components[single].id)
        .unwrap()
        .clone();
    price.id = "dois-pentes-loja".to_owned();
    price.component_id.clone_from(&pair.id);
    prices.push(price);
    components.push(pair);
    let catalog = make_catalog(components, prices);
    assert!(catalog.component_by_id("dois-pentes").is_some());
}
