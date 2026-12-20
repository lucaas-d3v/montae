//! Porte de `tests/unit/test_loaders.py`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::{LoadOutcome, load_catalog, load_catalog_or_unavailable};
use montador_backend::domain::enums::{CatalogState, Currency, Platform};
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
    payload["format_version"] = json!(3);
    assert_rejected(&payload, "supported versions are 1 and 2");
}

fn v2_payload() -> Value {
    let mut payload = valid_payload();
    payload["format_version"] = json!(2);
    payload["prices"][0]["id"] = json!("cpu1-oferta");
    payload
}

#[test]
fn v1_prices_get_ids_derived_from_component_and_store_in_file_order() {
    let mut payload = valid_payload();
    let copy = payload["prices"][0].clone();
    payload["prices"].as_array_mut().unwrap().push(copy);
    let catalog = load(&payload).unwrap();
    assert_eq!(catalog.format_version, Some(1));
    let ids: Vec<&str> = catalog
        .prices
        .iter()
        .map(|price| price.id.as_str())
        .collect();
    assert_eq!(ids, ["cpu1-loja-de-teste", "cpu1-loja-de-teste-2"]);
}

#[test]
fn v1_price_with_explicit_id_is_rejected() {
    let mut payload = valid_payload();
    payload["prices"][0]["id"] = json!("cpu1-oferta");
    assert_rejected(&payload, "unknown key(s): id");
}

#[test]
fn v2_keeps_the_explicit_price_id() {
    let catalog = load(&v2_payload()).unwrap();
    assert_eq!(catalog.format_version, Some(2));
    assert_eq!(catalog.prices[0].id, "cpu1-oferta");
    assert!(catalog.price_by_id("cpu1-oferta").is_some());
    assert!(catalog.price_by_id("cpu1-loja-de-teste").is_none());
}

#[test]
fn v2_price_requires_a_valid_unique_id() {
    let mut missing = v2_payload();
    missing["prices"][0].as_object_mut().unwrap().remove("id");
    assert_rejected(&missing, "prices[0].id is required");

    for invalid in [
        "Oferta",
        "oferta_1",
        "-oferta",
        "oferta-",
        "oferta--1",
        "oferta/1",
        "",
    ] {
        let mut payload = v2_payload();
        payload["prices"][0]["id"] = json!(invalid);
        let error = load(&payload).expect_err(invalid);
        assert!(error.contains("prices[0].id"), "{invalid}: {error}");
    }
    let mut too_long = v2_payload();
    too_long["prices"][0]["id"] = json!("a".repeat(121));
    assert_rejected(&too_long, "up to 120 characters");

    let mut duplicated = v2_payload();
    let copy = duplicated["prices"][0].clone();
    duplicated["prices"].as_array_mut().unwrap().push(copy);
    assert_rejected(
        &duplicated,
        "prices[1].id duplicates price id 'cpu1-oferta'",
    );
}

#[test]
fn affiliate_url_must_be_https_on_the_store_domain() {
    let with = |url: Option<&str>, affiliate: &str| {
        let mut payload = v2_payload();
        match url {
            Some(url) => payload["prices"][0]["url"] = json!(url),
            None => {
                payload["prices"][0].as_object_mut().unwrap().remove("url");
            }
        }
        payload["prices"][0]["affiliate_url"] = json!(affiliate);
        load(&payload)
    };
    let listing = Some("https://www.kabum.com.br/produto/1/peca");
    for accepted in [
        "https://www.kabum.com.br/produto/1/peca?tag=montae",
        "https://kabum.com.br/produto/1?tag=montae",
        "https://m.kabum.com.br/produto/1?tag=montae",
        "https://www.kabum.com.br:443/produto/1?tag=montae",
    ] {
        assert!(with(listing, accepted).is_ok(), "{accepted}");
    }
    for (rejected, fragment) in [
        (
            "http://www.kabum.com.br/produto/1?tag=montae",
            "must be an absolute https URL",
        ),
        (
            "https://www.amazon.com.br/dp/X?tag=montae",
            "must belong to the store domain kabum.com.br",
        ),
        (
            "https://evilkabum.com.br/produto/1",
            "must belong to the store domain",
        ),
        (
            "https://kabum.com.br.evil.test/produto/1",
            "must belong to the store domain",
        ),
        (
            "https://user@www.kabum.com.br/produto/1",
            "must not contain credentials",
        ),
        (
            "ftp://www.kabum.com.br/produto/1",
            "affiliate_url must be an absolute http(s) URL",
        ),
    ] {
        let error = with(listing, rejected).expect_err(rejected);
        assert!(error.contains(fragment), "{rejected}: {error}");
    }
    let error = with(None, "https://www.kabum.com.br/produto/1?tag=montae").unwrap_err();
    assert!(error.contains("requires the listing url"), "{error}");

    // O domínio da loja é o registrável: um anúncio num subdomínio aceita link no domínio principal.
    let marketplace = Some("https://produto.mercadolivre.com.br/MLB-1-peca");
    for accepted in [
        "https://www.mercadolivre.com.br/peca/p/MLB1?tag=montae",
        "https://mercadolivre.com.br/peca?tag=montae",
    ] {
        assert!(with(marketplace, accepted).is_ok(), "{accepted}");
    }
    for rejected in [
        "https://mercadolivre.com/sec/abc",
        "https://com.br/peca",
        "https://outraloja.com.br/peca",
    ] {
        let error = with(marketplace, rejected).expect_err(rejected);
        assert!(
            error.contains("must belong to the store domain mercadolivre.com.br"),
            "{rejected}: {error}"
        );
    }
    // Um anúncio no próprio sufixo público não define loja nenhuma.
    let error = with(Some("https://com.br/peca"), "https://loja.com.br/peca").unwrap_err();
    assert!(error.contains("must belong to the store domain"), "{error}");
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
