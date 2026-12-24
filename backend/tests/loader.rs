//! Porte de `test_loaders.py`, do antigo backend Python.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::{LoadOutcome, load_catalog, load_catalog_or_unavailable};
use montador_backend::domain::enums::{
    CatalogState, CpuSupportStatus, Currency, OfferOrigin, Platform, SupportSource,
};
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
fn affiliate_url_on_store_domain_is_accepted() {
    for (listing, affiliate) in [
        (
            "https://www.amazon.com.br/dp/B097K5J1SB",
            "https://www.amazon.com.br/dp/B097K5J1SB?tag=montae-20",
        ),
        (
            "https://www.amazon.com.br/dp/B097K5J1SB",
            "https://m.amazon.com.br/dp/B097K5J1SB?tag=montae-20",
        ),
        (
            "https://www.amazon.com.br/dp/B097K5J1SB",
            "https://amazon.com.br/dp/B097K5J1SB?tag=montae-20",
        ),
        (
            "https://produto.mercadolivre.com.br/MLB-123",
            "https://www.mercadolivre.com.br/p/MLB-123?aff=1",
        ),
    ] {
        let mut payload = valid_payload();
        payload["prices"][0]["origin"] = json!("api");
        payload["prices"][0]["url"] = json!(listing);
        payload["prices"][0]["affiliate_url"] = json!(affiliate);
        assert!(load(&payload).is_ok(), "{listing} -> {affiliate}");
    }
}

#[test]
fn affiliate_url_on_meli_la_is_accepted_only_for_mercado_livre_short_links() {
    let check = |listing: &str, affiliate: &str| {
        let mut payload = valid_payload();
        payload["prices"][0]["url"] = json!(listing);
        payload["prices"][0]["affiliate_url"] = json!(affiliate);
        load(&payload).is_ok()
    };
    let listing = "https://www.mercadolivre.com.br/p/MLB19444510";
    assert!(check(listing, "https://meli.la/2aBcD3e"));
    assert!(check(listing, "https://mercadolivre.com/sec/2aBcD3e"));
    for refused in [
        "http://meli.la/2aBcD3e",
        "https://meli.la",
        "https://meli.la/",
        "https://meli.la/2aBcD3e/extra",
        "https://meli.la/2aBcD3e?to=https://exemplo.com",
        "https://meli.la/2aBcD3e#x",
        "https://meli.la:8443/2aBcD3e",
        "https://sub.meli.la/2aBcD3e",
        "https://meli.la.exemplo.com/2aBcD3e",
    ] {
        assert!(!check(listing, refused), "{refused}");
    }
    assert!(!check(
        "https://www.kabum.com.br/produto/1",
        "https://meli.la/2aBcD3e"
    ));
}

#[test]
fn affiliate_url_on_awin_is_accepted_only_for_valid_kabum_links() {
    let kabum_url = "https://www.kabum.com.br/produto/998284/cpu-xeon";
    let encoded = "https%3A%2F%2Fwww.kabum.com.br%2Fproduto%2F998284%2Fcpu-xeon";

    for affiliate in [
        format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}"),
        format!("https://www.awin1.com/cread.php?ued={encoded}&awinaffid=3196224&awinmid=17729"),
        format!(
            "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&clickref=montae&ued={encoded}"
        ),
        format!(
            "https://www.awin1.com:443/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}"
        ),
    ] {
        let mut payload = valid_payload();
        payload["prices"][0]["store"] = json!("KaBuM!");
        payload["prices"][0]["url"] = json!(kabum_url);
        payload["prices"][0]["affiliate_url"] = json!(affiliate);
        assert!(load(&payload).is_ok(), "should accept {affiliate}");
    }

    let invalid_cases = [
        ("http scheme", "Amazon Brasil", "https://www.amazon.com.br/dp/1", "http://www.amazon.com.br/dp/1?tag=x".to_owned()),
        ("missing url", "KaBuM!", "", format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}")),
        ("userinfo", "KaBuM!", kabum_url, "https://user:pass@www.kabum.com.br/produto/998284/cpu-xeon?tag=1".to_owned()),
        ("other store domain", "Amazon Brasil", "https://www.amazon.com.br/dp/1", "https://amzn.to/abc".to_owned()),
        ("whitespace", "KaBuM!", kabum_url, "https://www.kabum.com.br/produto/998284/cpu-xeon?tag=a b".to_owned()),
        ("awin for non-kabum store", "Amazon Brasil", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}")),
        ("awin for kabum with non-kabum url", "KaBuM!", "https://www.amazon.com.br/dp/1", "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued=https%3A%2F%2Fwww.amazon.com.br%2Fdp%2F1".to_owned()),
        ("bare awin1.com", "KaBuM!", kabum_url, format!("https://awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}")),
        ("wrong path", "KaBuM!", kabum_url, format!("https://www.awin1.com/other.php?awinmid=17729&awinaffid=3196224&ued={encoded}")),
        ("wrong awinmid", "KaBuM!", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=99999&awinaffid=3196224&ued={encoded}")),
        ("wrong awinaffid", "KaBuM!", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=123456&ued={encoded}")),
        ("mismatched ued", "KaBuM!", kabum_url, "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued=https%3A%2F%2Fwww.kabum.com.br%2Fproduto%2Fother".to_owned()),
        ("missing ued", "KaBuM!", kabum_url, "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224".to_owned()),
        ("duplicate awinmid", "KaBuM!", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=17729&awinmid=17729&awinaffid=3196224&ued={encoded}")),
        ("duplicate ued", "KaBuM!", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}&ued={encoded}")),
        ("extra query param", "KaBuM!", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&p=1&ued={encoded}")),
        ("fragment", "KaBuM!", kabum_url, format!("https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}#top")),
        ("non-443 port", "KaBuM!", kabum_url, format!("https://www.awin1.com:8443/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}")),
        ("http awin", "KaBuM!", kabum_url, format!("http://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued={encoded}")),
    ];

    for (label, store, listing, affiliate) in invalid_cases {
        let mut payload = valid_payload();
        payload["prices"][0]["store"] = json!(store);
        // Sem isto, as ofertas da Amazon cairiam pela origem, e não pelo link.
        payload["prices"][0]["origin"] = json!("api");
        if listing.is_empty() {
            payload["prices"][0].as_object_mut().unwrap().remove("url");
        } else {
            payload["prices"][0]["url"] = json!(listing);
        }
        payload["prices"][0]["affiliate_url"] = json!(affiliate);
        assert!(
            load(&payload).is_err(),
            "{label}: should reject {affiliate}"
        );
    }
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

/// A regra do Programa de Associados está em docs/AFFILIATES.md.
#[test]
fn an_amazon_price_is_only_accepted_from_the_official_api() {
    let offer = |store: &str, url: Option<&str>, origin: Option<&str>| {
        let mut payload = valid_payload();
        let price = payload["prices"][0].as_object_mut().unwrap();
        price.insert("store".to_owned(), json!(store));
        price.insert("url".to_owned(), json!(url));
        price.insert("origin".to_owned(), json!(origin));
        price.remove("affiliate_url");
        payload
    };
    let page = "https://www.amazon.com.br/dp/B07V3S6CTN";
    for (store, url) in [
        ("Amazon Brasil", Some(page)),
        ("amazon", None),
        ("Amazon.com.br", Some("https://www.kabum.com.br/produto/1")),
        ("Outra loja", Some(page)),
        ("Outra loja", Some("https://amzn.to/abc")),
    ] {
        for origin in [Some("manual"), None] {
            assert_rejected(&offer(store, url, origin), "official API");
        }
        assert!(
            load(&offer(store, url, Some("api"))).is_ok(),
            "{store} {url:?}"
        );
    }
    let other = offer(
        "Amazonas Informática",
        Some("https://amazonas.example/1"),
        Some("manual"),
    );
    assert!(load(&other).is_ok());
}

// ---- Preço à vista / PIX

#[test]
fn pix_price_cents_is_optional_and_validated() {
    let without = load(&valid_payload()).unwrap();
    assert_eq!(without.prices[0].pix_price_cents, None);

    let mut equal = valid_payload();
    let price = equal["prices"][0]["price_cents"].clone();
    equal["prices"][0]["pix_price_cents"] = price.clone();
    let loaded = load(&equal).unwrap();
    assert_eq!(loaded.prices[0].pix_price_cents, price.as_u64());

    let mut lower = valid_payload();
    lower["prices"][0]["price_cents"] = json!(100_000);
    lower["prices"][0]["pix_price_cents"] = json!(85_000);
    assert_eq!(
        load(&lower).unwrap().prices[0].pix_price_cents,
        Some(85_000)
    );

    let mut null_pix = valid_payload();
    null_pix["prices"][0]["pix_price_cents"] = json!(null);
    assert_eq!(load(&null_pix).unwrap().prices[0].pix_price_cents, None);

    let mut zero = valid_payload();
    zero["prices"][0]["pix_price_cents"] = json!(0);
    assert_rejected(&zero, "pix_price_cents must be positive");

    let mut higher = valid_payload();
    higher["prices"][0]["price_cents"] = json!(100_000);
    higher["prices"][0]["pix_price_cents"] = json!(100_001);
    assert_rejected(&higher, "not exceed price_cents");

    let mut negative = valid_payload();
    negative["prices"][0]["pix_price_cents"] = json!(-1);
    assert_rejected(&negative, "must not be negative");

    let mut text = valid_payload();
    text["prices"][0]["pix_price_cents"] = json!("85000");
    assert_rejected(&text, "must be an integer");
}

#[test]
fn import_tax_and_api_origin_are_validated() {
    let mut data = valid_payload();
    data["prices"][0]["import_tax_cents"] = json!(1);
    data["prices"][0]["origin"] = json!("api");
    let loaded = load(&data).unwrap();
    assert_eq!(loaded.prices[0].import_tax_cents, Some(1));

    let tax = data["prices"][0]["price_cents"].clone();
    data["prices"][0]["import_tax_cents"] = tax;
    assert_rejected(&data, "import_tax_cents must be lower than price_cents");
    data["prices"][0]["import_tax_cents"] = json!(-1);
    assert_rejected(&data, "import_tax_cents must be a non-negative");
}

/// Uma placa-mãe com a lista de processadores e o processador que ela cita.
fn payload_with_cpu_support(entry: Value) -> Value {
    let mut payload = valid_payload();
    payload["components"].as_array_mut().unwrap().push(json!({
        "id": "mb1",
        "component_type": "motherboard",
        "name": "Placa de teste",
        "cpu_support": [entry],
    }));
    payload
}

fn cpu_support_entry() -> Value {
    json!({
        "cpu_id": "cpu1",
        "status": "supported",
        "min_bios": "F10",
        "source": "manufacturer",
        "source_url": "https://example.test/cpus",
        "checked_at": "2026-12-22",
    })
}

#[test]
fn cpu_support_is_loaded_with_its_source() {
    let catalog = load(&payload_with_cpu_support(cpu_support_entry())).unwrap();
    let entry = &catalog.component_by_id("mb1").unwrap().cpu_support[0];
    assert_eq!(entry.cpu_id, "cpu1");
    assert_eq!(entry.status, CpuSupportStatus::Supported);
    assert_eq!(entry.min_bios.as_deref(), Some("F10"));
    assert_eq!(entry.source, SupportSource::Manufacturer);
}

#[test]
fn cpu_support_mistakes_are_rejected() {
    for (field, value, fragment) in [
        ("cpu_id", json!("cpu-errada"), "references unknown cpu"),
        ("cpu_id", json!("mb1"), "references unknown cpu"),
        ("status", json!("talvez"), "status must be one of"),
        ("status", json!("beta_bios_only"), "min_bios only applies"),
        ("source", json!("forum"), "source must be one of"),
        ("bios_unlisted", json!(true), "bios_unlisted only applies"),
        ("bios_unlisted", json!("sim"), "must be a boolean"),
        (
            "source_url",
            json!("cpus"),
            "source_url must be an absolute",
        ),
        (
            "checked_at",
            json!("22/12/2026"),
            "checked_at must be an ISO",
        ),
        ("extra", json!("x"), "unknown key"),
    ] {
        let mut entry = cpu_support_entry();
        entry[field] = value;
        assert_rejected(&payload_with_cpu_support(entry), fragment);
    }

    let mut twice = payload_with_cpu_support(cpu_support_entry());
    twice["components"][1]["cpu_support"] = json!([cpu_support_entry(), cpu_support_entry()]);
    assert_rejected(&twice, "duplicate cpu_support");

    let mut on_cpu = valid_payload();
    on_cpu["components"][0]["cpu_support"] = json!([cpu_support_entry()]);
    assert_rejected(&on_cpu, "only applies to motherboards");
}

fn included_cooler_entry() -> Value {
    json!({
        "name": "Cooler da caixa",
        "height_mm": 54,
        "source_url": "https://example.test/cpu",
        "height_source_url": "https://example.test/cooler",
        "checked_at": "2026-12-22",
    })
}

#[test]
fn the_included_cooler_is_loaded_and_checked() {
    let mut payload = valid_payload();
    payload["components"][0]["included_cooler"] = included_cooler_entry();
    let catalog = load(&payload).unwrap();
    let cooler = catalog.component_by_id("cpu1").unwrap();
    let cooler = cooler.included_cooler.as_ref().unwrap();
    assert_eq!(
        (cooler.name.as_str(), cooler.height_mm),
        ("Cooler da caixa", 54)
    );

    for (field, value, fragment) in [
        ("name", json!(" "), "name must be"),
        ("height_mm", json!("54"), "height_mm must be a positive"),
        ("height_mm", json!(0), "height_mm must be positive"),
        ("height_mm", json!(-1), "height_mm must be a positive"),
        ("source_url", json!("cpu"), "source_url must be an absolute"),
        ("height_source_url", json!("x"), "height_source_url must be"),
        ("checked_at", json!("ontem"), "checked_at must be an ISO"),
        ("extra", json!(1), "unknown key"),
    ] {
        let mut wrong = payload.clone();
        wrong["components"][0]["included_cooler"][field] = value;
        assert_rejected(&wrong, fragment);
    }

    let mut on_board = payload_with_cpu_support(cpu_support_entry());
    on_board["components"][1]["included_cooler"] = included_cooler_entry();
    assert_rejected(&on_board, "only applies to cpus");
}
