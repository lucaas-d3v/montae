//! Porte de `tests/unit/test_loaders.py`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::{LoadOutcome, load_catalog, load_catalog_or_unavailable};
use montador_backend::domain::enums::{CatalogState, Currency, OfferOrigin, Platform};
use serde_json::{Value, json};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Diretório temporário removido ao fim do teste.
struct TempCatalog(PathBuf);

impl TempCatalog {
    fn dir() -> PathBuf {
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("montador-loader-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn with_text(text: &[u8]) -> Self {
        let path = Self::dir().join("catalog.json");
        std::fs::write(&path, text).unwrap();
        Self(path)
    }

    fn with(payload: &Value) -> Self {
        Self::with_text(payload.to_string().as_bytes())
    }
}

impl Drop for TempCatalog {
    fn drop(&mut self) {
        if let Some(parent) = self.0.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

fn valid_payload() -> Value {
    json!({
        "format_version": 1,
        "updated_at": "2026-10-25T16:00:00Z",
        "components": [{
            "id": "cpu1",
            "component_type": "cpu",
            "name": "CPU de teste",
            "brand": "Fabricante",
            "platform": "intel_xeon_lga2011_3",
            "socket": "LGA2011-3",
            "specs": {"tdp_watts": "105"},
            "notes": "nota",
        }],
        "prices": [{
            "component_id": "cpu1",
            "store": "Loja de teste",
            "price_cents": 123_456,
            "currency": "BRL",
            "url": "https://example.test/produto/cpu1",
            "affiliate_url": "https://example.test/afiliado/cpu1",
            "in_stock": true,
            "observed_at": "2026-10-25T16:00:00Z",
            "source": "página de teste",
            "note": "preço regular",
        }],
    })
}

fn load(payload: &Value) -> Result<Catalog, String> {
    let file = TempCatalog::with(payload);
    load_catalog_or_unavailable(&file.0).map_err(|error| error.0)
}

fn assert_rejected(payload: &Value, fragment: &str) {
    let error = load(payload).expect_err("o catálogo deveria ser rejeitado");
    assert!(
        error.contains(fragment),
        "{error:?} não contém {fragment:?}"
    );
}

#[test]
fn load_catalog_parses_valid_file() {
    let catalog = load(&valid_payload()).unwrap();
    assert_eq!(catalog.state, CatalogState::Loaded);
    assert_eq!(catalog.format_version, Some(1));
    assert_eq!(catalog.updated_at.as_deref(), Some("2026-10-25T16:00:00Z"));
    assert_eq!(catalog.components.len(), 1);
    assert_eq!(catalog.prices.len(), 1);
    let component = &catalog.components[0];
    assert_eq!(component.id, "cpu1");
    assert_eq!(component.platform, Platform::IntelXeonLga2011_3);
    assert_eq!(component.specs.get("tdp_watts"), Some("105"));
    let price = &catalog.prices[0];
    assert_eq!(price.component_id, "cpu1");
    assert_eq!(price.price_cents, 123_456);
    assert_eq!(price.currency, Currency::Brl);
    assert!(price.affiliate());
    assert_eq!(
        price.affiliate_url.as_deref(),
        Some("https://example.test/afiliado/cpu1")
    );
    assert_eq!(price.note.as_deref(), Some("preço regular"));
}

#[test]
fn empty_valid_catalog_is_loaded_as_empty() {
    let catalog = load(&json!({
        "format_version": 1,
        "updated_at": "2026-10-25T16:00:00Z",
        "components": [],
        "prices": [],
    }))
    .unwrap();
    assert_eq!(catalog.state, CatalogState::Empty);
    assert!(catalog.components.is_empty());
    assert!(catalog.prices.is_empty());
    assert!(catalog.explanation.is_some());
}

#[test]
fn missing_file_is_reported_without_substituting_fake_data() {
    let dir = TempCatalog::dir();
    let missing = dir.join("missing.json");
    assert!(matches!(load_catalog(&missing), Err(LoadOutcome::NotFound)));

    let catalog = load_catalog_or_unavailable(&missing).unwrap();
    assert_eq!(catalog.state, CatalogState::Unavailable);
    assert!(catalog.components.is_empty());
    assert!(
        catalog
            .explanation
            .unwrap()
            .contains(missing.to_str().unwrap())
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn malformed_json_is_not_silently_discarded() {
    let file = TempCatalog::with_text(b"{");
    assert!(
        load_catalog_or_unavailable(&file.0)
            .unwrap_err()
            .0
            .contains("invalid JSON")
    );
}

#[test]
fn invalid_utf8_is_rejected() {
    let file = TempCatalog::with_text(b"\xff");
    assert!(
        load_catalog_or_unavailable(&file.0)
            .unwrap_err()
            .0
            .contains("not valid UTF-8")
    );
}

#[test]
fn duplicate_component_id_is_rejected() {
    let mut payload = valid_payload();
    let first = payload["components"][0].clone();
    payload["components"].as_array_mut().unwrap().push(first);
    assert_rejected(&payload, "duplicates component id");
}

#[test]
fn price_referencing_unknown_component_is_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["component_id"] = json!("missing");
    assert_rejected(&payload, "references unknown component");
}

#[test]
fn float_price_cents_are_rejected_instead_of_rounded() {
    let mut payload = valid_payload();
    payload["prices"][0]["price_cents"] = json!(123_456.7);
    assert_rejected(&payload, "integer number of cents");
}

#[test]
fn negative_price_cents_are_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["price_cents"] = json!(-1);
    assert_rejected(&payload, "must not be negative");
}

#[test]
fn unknown_keys_are_rejected() {
    let mut payload = valid_payload();
    payload["components"][0]["unexpected"] = json!("value");
    assert_rejected(&payload, "unknown key");
    let mut payload = valid_payload();
    payload["unexpected"] = json!(1);
    assert_rejected(&payload, "unknown key");
}

#[test]
fn unsupported_format_version_is_rejected() {
    let mut payload = valid_payload();
    payload["format_version"] = json!(2);
    assert_rejected(&payload, "unsupported catalog format_version");
}

#[test]
fn timestamp_without_timezone_is_rejected() {
    let mut payload = valid_payload();
    payload["updated_at"] = json!("2026-10-25T16:00:00");
    assert_rejected(&payload, "timezone");
}

#[test]
fn non_http_product_url_is_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["url"] = json!("ftp://example.test/produto");
    assert_rejected(&payload, "absolute http");
}

#[test]
fn non_string_spec_value_is_rejected() {
    let mut payload = valid_payload();
    payload["components"][0]["specs"] = json!({"tdp_watts": 105});
    assert_rejected(&payload, "must be a string");
}

#[test]
fn affiliate_url_equal_to_listing_url_is_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["affiliate_url"] = payload["prices"][0]["url"].clone();
    assert_rejected(&payload, "distinct affiliate link");
}

#[test]
fn image_fields_are_validated() {
    let mut payload = valid_payload();
    payload["components"][0]["image_url"] = json!("/img/products/a.jpg");
    payload["components"][0]["image_source_url"] = json!("https://example.test/a");
    payload["components"][0]["image_verified_at"] = json!("2026-10-27");
    assert!(load(&payload).is_ok());

    let mut bad = payload.clone();
    bad["components"][0]["image_url"] = json!("img/a.jpg");
    assert_rejected(&bad, "project path");
    let mut bad = payload.clone();
    bad["components"][0]["image_source_url"] = json!("/a");
    assert_rejected(&bad, "absolute http");
    let mut bad = payload;
    bad["components"][0]["image_verified_at"] = json!("20261027");
    assert_rejected(&bad, "YYYY-MM-DD");
}

#[test]
fn prices_cannot_exist_without_components() {
    let mut payload = valid_payload();
    payload["components"] = json!([]);
    assert_rejected(&payload, "references unknown component");
}

#[test]
fn a_price_of_zero_is_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["price_cents"] = json!(0);
    assert_rejected(&payload, "price_cents must be positive");
}

// ---- Origem da oferta (C-02, 02/11/2026)

#[test]
fn a_price_records_its_manual_origin() {
    let mut payload = valid_payload();
    payload["prices"][0]["origin"] = json!("manual");
    let catalog = load(&payload).unwrap();
    assert_eq!(catalog.prices[0].origin, Some(OfferOrigin::Manual));
}

#[test]
fn a_price_without_origin_keeps_it_unknown() {
    let catalog = load(&valid_payload()).unwrap();
    assert_eq!(catalog.prices[0].origin, None);
}

#[test]
fn an_unsupported_origin_is_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["origin"] = json!("scraping");
    assert_rejected(&payload, "origin");
}
