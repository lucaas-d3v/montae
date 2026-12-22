//! Porte de `test_domain.py`, do antigo backend Python.
//!
//! Sem equivalente porque o sistema de tipos os torna impossíveis: valores não `str` em `specs`,
//! `Money` booleano ou float, `Money` negativo e referência de tempo sem timezone.

mod common;

use common::{make_catalog, make_component, make_price, make_price_in};
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::domain::compat::CompatResult;
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{
    CatalogState, CompatStatus, ComponentType, Currency, Platform,
};
use montador_backend::domain::price::{Money, PriceRecord, parse_utc_micros};

#[test]
fn component_types_match_legacy_domain() {
    let values: Vec<&str> = ComponentType::ALL.iter().map(|t| t.as_str()).collect();
    assert_eq!(
        values,
        [
            "cpu",
            "motherboard",
            "ram",
            "storage",
            "gpu",
            "psu",
            "cooler",
            "case",
            "other"
        ]
    );
}

#[test]
fn platform_values_match_legacy_domain() {
    assert_eq!(Platform::AmdAm5.as_str(), "amd_am5");
    assert_eq!(
        Platform::IntelXeonLga2011_3.as_str(),
        "intel_xeon_lga2011_3"
    );
    assert_eq!(Platform::Unknown.as_str(), "unknown");
}

#[test]
fn compatibility_status_has_three_values() {
    let values: Vec<&str> = CompatStatus::ALL.iter().map(|t| t.as_str()).collect();
    assert_eq!(values, ["confirmed", "unknown", "incompatible"]);
}

#[test]
fn component_rejects_blank_id() {
    for id in ["", "   "] {
        assert!(make_component(id, ComponentType::Cpu).validate().is_err());
    }
}

#[test]
fn component_rejects_blank_name() {
    assert!(
        Component::new("cpu1", ComponentType::Cpu, " ")
            .validate()
            .is_err()
    );
}

#[test]
fn component_rejects_blank_socket() {
    let component = Component {
        socket: Some(" ".to_owned()),
        ..make_component("cpu1", ComponentType::Cpu)
    };
    assert!(component.validate().is_err());
}

#[test]
fn component_rejects_duplicate_spec_conflicts() {
    let component = Component {
        spec_conflicts: vec!["a".to_owned(), "a".to_owned()],
        ..make_component("cpu1", ComponentType::Cpu)
    };
    assert!(
        component
            .validate()
            .unwrap_err()
            .contains("duplicate spec conflict")
    );
}

#[test]
fn money_uses_exact_integer_cents_and_same_currency() {
    let total = Money::new(100_000, Currency::Brl)
        .checked_add(Money::new(25_000, Currency::Brl))
        .unwrap();
    assert_eq!(total, Money::new(125_000, Currency::Brl));
}

#[test]
fn money_rejects_mixed_currency_addition() {
    let error = Money::new(100, Currency::Brl)
        .checked_add(Money::new(100, Currency::Usd))
        .unwrap_err();
    assert!(error.contains("different currencies"));
}

#[test]
fn price_record_requires_provenance_and_valid_cents() {
    let record = make_price("cpu1", 123_456);
    assert_eq!(record.price_cents, 123_456);
    assert_eq!(record.currency, Currency::Brl);
    assert_eq!(record.last_updated_iso8601, "2024-01-01T00:00:00Z");
    assert_eq!(record.source, "teste");
    assert!(record.validate().is_ok());

    let without_store = PriceRecord::new(
        "cpu1",
        "",
        1,
        Currency::Brl,
        "2024-01-01T00:00:00Z",
        "teste",
    );
    assert!(without_store.validate().is_err());
}

#[test]
fn catalog_queries_components_and_first_matching_price() {
    let catalog = make_catalog(
        vec![
            make_component("cpu1", ComponentType::Cpu),
            make_component("ram1", ComponentType::Ram),
        ],
        vec![
            make_price("cpu1", 100_000),
            make_price("cpu1", 50_000),
            make_price_in("cpu1", 99_999, Currency::Usd),
        ],
    );
    let cpus: Vec<&str> = catalog
        .components_of_type(ComponentType::Cpu)
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(cpus, ["cpu1"]);
    assert_eq!(catalog.component_by_id("ram1").unwrap().id, "ram1");
    assert!(catalog.component_by_id("missing").is_none());
    assert_eq!(
        catalog
            .price_for("cpu1", Currency::Brl, micros("2024-01-15T00:00:00Z"))
            .unwrap()
            .price_cents,
        50_000
    );
    assert!(
        catalog
            .price_for("cpu1", Currency::Eur, micros("2024-01-15T00:00:00Z"))
            .is_none()
    );
}

#[test]
fn catalog_rejects_duplicate_component_ids() {
    let error = Catalog::new(CatalogParts {
        components: vec![
            make_component("cpu1", ComponentType::Cpu),
            make_component("cpu1", ComponentType::Cpu),
        ],
        ..CatalogParts::default()
    })
    .unwrap_err();
    assert!(error.contains("duplicate component id"));
}

#[test]
fn compat_result_keeps_status_and_reason() {
    let result = CompatResult::new(CompatStatus::Confirmed, "socket match", "socket_match");
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.reason, "socket match");
}

#[test]
fn affiliate_flag_is_derived_from_affiliate_url() {
    let plain = make_price("cpu1", 100);
    assert!(!plain.affiliate());
    assert!(plain.affiliate_url.is_none());

    let mut affiliate = make_price("cpu1", 100);
    affiliate.url = Some("https://example.test/produto".to_owned());
    affiliate.affiliate_url = Some("https://example.test/afiliado".to_owned());
    assert!(affiliate.affiliate());
    assert!(affiliate.validate().is_ok());
}

#[test]
fn affiliate_url_cannot_be_the_listing_url() {
    let mut record = make_price("cpu1", 100);
    record.url = Some("https://example.test/produto".to_owned());
    record.affiliate_url = record.url.clone();
    assert!(
        record
            .validate()
            .unwrap_err()
            .contains("distinct affiliate link")
    );
}

#[test]
fn catalog_rejects_price_for_unknown_component() {
    let error = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![make_price("missing", 100)],
        ..CatalogParts::default()
    })
    .unwrap_err();
    assert!(error.contains("unknown component"));
}

fn micros(text: &str) -> i64 {
    parse_utc_micros(text).unwrap()
}

#[test]
fn catalog_price_freshness_uses_the_current_time_reference() {
    let catalog = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![make_price("cpu1", 100)],
        updated_at: Some("2024-01-15T00:00:00Z".to_owned()),
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .unwrap();
    let price = catalog
        .price_for("cpu1", Currency::Brl, micros("2024-01-15T00:00:00Z"))
        .unwrap();

    assert!(!catalog.is_price_stale(price, micros("2024-01-15T00:00:00Z")));
    assert!(catalog.is_price_stale(price, micros("2024-03-01T00:00:00Z")));
}

#[test]
fn catalog_without_updated_at_uses_price_observation_time() {
    let catalog = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![make_price("cpu1", 100)],
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .unwrap();
    let price = catalog
        .price_for("cpu1", Currency::Brl, micros("2024-01-15T00:00:00Z"))
        .unwrap();

    assert!(!catalog.is_price_stale(price, micros("2024-01-15T00:00:00Z")));
    assert!(catalog.is_price_stale(price, micros("2024-03-01T00:00:00Z")));
}

#[test]
fn freshness_window_boundary_is_exclusive() {
    let catalog = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        prices: vec![make_price("cpu1", 100)],
        max_price_age_days: 30,
        ..CatalogParts::default()
    })
    .unwrap();
    let price = catalog
        .price_for("cpu1", Currency::Brl, micros("2024-01-15T00:00:00Z"))
        .unwrap();

    assert!(!catalog.is_price_stale(price, micros("2024-01-31T00:00:00Z")));
    assert!(catalog.is_price_stale(price, micros("2024-01-31T00:00:00.000001Z")));
}

#[test]
fn invalid_timestamp_is_not_evaluable_rather_than_stale() {
    let catalog = make_catalog(
        vec![make_component("cpu1", ComponentType::Cpu)],
        vec![PriceRecord::new(
            "cpu1",
            "loja",
            1,
            Currency::Brl,
            "ontem",
            "teste",
        )],
    );
    let price = catalog
        .price_for("cpu1", Currency::Brl, micros("2024-01-15T00:00:00Z"))
        .unwrap();
    assert!(!catalog.is_price_stale(price, i64::MAX / 2));
}

#[test]
fn empty_and_unavailable_catalog_states_are_explicit() {
    let empty = Catalog::empty(Some("sem catálogo"));
    assert_eq!(empty.state, CatalogState::Empty);
    assert_eq!(empty.explanation.as_deref(), Some("sem catálogo"));

    let unavailable = Catalog::unavailable("arquivo ausente");
    assert_eq!(unavailable.state, CatalogState::Unavailable);
    assert_eq!(unavailable.explanation.as_deref(), Some("arquivo ausente"));

    let error = Catalog::new(CatalogParts {
        components: vec![make_component("cpu1", ComponentType::Cpu)],
        state: CatalogState::Unavailable,
        explanation: Some("inconsistente".to_owned()),
        ..CatalogParts::default()
    })
    .unwrap_err();
    assert!(error.contains("must not contain components"));
}

#[test]
fn catalog_state_describes_its_contents() {
    let loaded = make_catalog(vec![make_component("cpu1", ComponentType::Cpu)], vec![]);
    assert_eq!(loaded.state, CatalogState::Loaded);
    assert_eq!(make_catalog(vec![], vec![]).state, CatalogState::Empty);
}

#[test]
fn cheapest_usable_offer_wins_and_unusable_ones_never_hide_it() {
    let at = micros("2024-01-15T00:00:00Z");
    let mut national = make_price("cpu1", 59_499);
    national.in_stock = Some(true);
    let mut imported = make_price("cpu1", 6_601);
    imported.in_stock = Some(true);
    imported.import_tax_cents = Some(1_320);
    let mut sold_out = make_price("cpu1", 1_000);
    sold_out.in_stock = Some(false);
    let component = || vec![make_component("cpu1", ComponentType::Cpu)];

    let catalog = make_catalog(
        component(),
        vec![national.clone(), sold_out.clone(), imported],
    );
    let chosen = catalog.price_for("cpu1", Currency::Brl, at).unwrap();
    assert_eq!(chosen.price_cents, 6_601);
    assert_eq!(chosen.import_tax_cents, Some(1_320));

    let catalog = make_catalog(component(), vec![sold_out, national]);
    let chosen = catalog.price_for("cpu1", Currency::Brl, at).unwrap();
    assert_eq!(chosen.price_cents, 59_499);
}

#[test]
fn import_tax_must_be_part_of_the_price() {
    let mut price = make_price("cpu1", 100);
    price.import_tax_cents = Some(100);
    assert!(price.validate().unwrap_err().contains("import_tax_cents"));
}
