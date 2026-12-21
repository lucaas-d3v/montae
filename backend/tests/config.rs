//! Configuração por ambiente.

use montador_backend::clock::Clock;
use montador_backend::config::{Config, default_catalog_path};
#[cfg(feature = "e2e-clock")]
use montador_backend::domain::price::parse_utc_micros;

fn config(entries: &[(&str, &str)]) -> Result<Config, String> {
    Config::from_lookup(|name| {
        entries
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    })
}

#[test]
fn defaults_match_the_development_setup() {
    let config = config(&[]).unwrap();
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.port, 8080);
    assert_eq!(config.fresh_price_days, 7);
    assert_eq!(config.max_price_age_days, 30);
    assert_eq!(config.catalog_path, default_catalog_path());
    assert!(default_catalog_path().ends_with("data/catalog.json"));
}

#[test]
fn empty_values_count_as_absent() {
    let config = config(&[("MONTADOR_CATALOG_PATH", ""), ("MONTADOR_PORT", "")]).unwrap();
    assert_eq!(config.catalog_path, default_catalog_path());
    assert_eq!(config.port, 8080);
}

#[test]
fn values_are_read_and_invalid_port_is_rejected() {
    let parsed = config(&[
        ("MONTADOR_CATALOG_PATH", "/x/c.json"),
        ("MONTADOR_HOST", "0.0.0.0"),
        ("MONTADOR_PORT", "9000"),
    ])
    .unwrap();
    assert_eq!(parsed.catalog_path.to_str(), Some("/x/c.json"));
    assert_eq!(parsed.host, "0.0.0.0");
    assert_eq!(parsed.port, 9000);
    assert!(config(&[("MONTADOR_PORT", "abc")]).is_err());
    assert!(config(&[("MONTADOR_PORT", "70000")]).is_err());
}

#[test]
fn port_env_is_used_and_montador_port_takes_precedence() {
    assert_eq!(config(&[("PORT", "10000")]).unwrap().port, 10000);
    assert_eq!(
        config(&[("PORT", "10000"), ("MONTADOR_PORT", "9000")])
            .unwrap()
            .port,
        9000
    );
    assert_eq!(
        config(&[("PORT", "10000"), ("MONTADOR_PORT", "")])
            .unwrap()
            .port,
        10000
    );
    let error = config(&[("PORT", "abc")]).unwrap_err();
    assert!(error.contains("PORT"));
    assert!(config(&[("PORT", "70000")]).is_err());
}

#[test]
fn cors_origins_are_normalized_and_invalid_values_stop_the_startup() {
    assert!(config(&[]).unwrap().cors_origins.configured().is_empty());
    let parsed = config(&[(
        "MONTADOR_CORS_ORIGINS",
        " https://App.Test/ , ,http://localhost:3000",
    )])
    .unwrap();
    assert_eq!(
        parsed.cors_origins.configured(),
        ["https://app.test", "http://localhost:3000"]
    );
    for invalid in [
        "*",
        "https://*.test",
        "app.test",
        "https://app.test/caminho",
        "ftp://app.test",
        "https://",
        "https://app.test:porta",
    ] {
        let result = config(&[("MONTADOR_CORS_ORIGINS", invalid)]);
        assert!(result.is_err(), "{invalid} deveria ser recusada");
    }
}

#[test]
fn concurrent_searches_have_a_default_and_can_be_configured() {
    assert_eq!(config(&[]).unwrap().max_concurrent_searches, 4);
    let parsed = config(&[("MONTADOR_MAX_CONCURRENT_SEARCHES", "2")]).unwrap();
    assert_eq!(parsed.max_concurrent_searches, 2);
}

#[test]
fn invalid_concurrent_searches_are_rejected() {
    for value in ["0", "-1", "muitas"] {
        let error = config(&[("MONTADOR_MAX_CONCURRENT_SEARCHES", value)]).unwrap_err();
        assert!(
            error.contains("MONTADOR_MAX_CONCURRENT_SEARCHES"),
            "{error}"
        );
    }
}

#[test]
fn price_windows_are_configurable_and_validated() {
    let parsed = config(&[
        ("MONTADOR_PRICE_FRESH_DAYS", "10"),
        ("MONTADOR_PRICE_MAX_AGE_DAYS", "45"),
    ])
    .unwrap();
    assert_eq!(parsed.fresh_price_days, 10);
    assert_eq!(parsed.max_price_age_days, 45);

    let inverted = config(&[
        ("MONTADOR_PRICE_FRESH_DAYS", "31"),
        ("MONTADOR_PRICE_MAX_AGE_DAYS", "30"),
    ]);
    assert!(inverted.is_err());

    for invalid in ["-1", "sete"] {
        assert!(config(&[("MONTADOR_PRICE_FRESH_DAYS", invalid)]).is_err());
        assert!(config(&[("MONTADOR_PRICE_MAX_AGE_DAYS", invalid)]).is_err());
    }
}

// ---- Relógio de referência, só para E2E

#[cfg(not(feature = "e2e-clock"))]
#[test]
fn production_builds_ignore_the_reference_time() {
    // Produção nunca congela o relógio: sem a feature `e2e-clock`, a variável não tem efeito.
    let parsed = config(&[("MONTADOR_REFERENCE_TIME", "2026-11-01T13:52:45Z")]).unwrap();
    assert_eq!(parsed.clock, Clock::System);
}

#[cfg(feature = "e2e-clock")]
#[test]
fn end_to_end_builds_read_a_fixed_reference_time() {
    let parsed = config(&[("MONTADOR_REFERENCE_TIME", "2026-11-01T13:52:45Z")]).unwrap();
    assert_eq!(
        parsed.clock,
        Clock::Fixed(parse_utc_micros("2026-11-01T13:52:45Z").unwrap())
    );
    assert!(config(&[("MONTADOR_REFERENCE_TIME", "ontem")]).is_err());
    assert_eq!(config(&[]).unwrap().clock, Clock::System);
}
