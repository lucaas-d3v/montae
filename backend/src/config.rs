//! Configuração por variáveis de ambiente.

use std::path::{Path, PathBuf};

use crate::api::cors::AllowedOrigins;
use crate::api::limits::DEFAULT_MAX_CONCURRENT_SEARCHES;
use crate::clock::Clock;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8080;

/// Configuração validada da aplicação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub catalog_path: PathBuf,
    pub host: String,
    pub port: u16,
    pub cors_origins: AllowedOrigins,
    pub max_concurrent_searches: usize,
    pub clock: Clock,
}

impl Config {
    /// Lê `MONTADOR_CATALOG_PATH`, `MONTADOR_HOST`, `MONTADOR_PORT`, `PORT`, `MONTADOR_CORS_ORIGINS` e
    /// `MONTADOR_MAX_CONCURRENT_SEARCHES`. Com a feature `e2e-clock`, também `MONTADOR_REFERENCE_TIME`.
    /// Valores vazios valem como ausentes. `MONTADOR_PORT` tem precedência sobre `PORT`, a variável
    /// definida por plataformas como o Render.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let value = |name: &str| lookup(name).filter(|value| !value.is_empty());
        let port_setting = ["MONTADOR_PORT", "PORT"]
            .into_iter()
            .find_map(|name| value(name).map(|raw| (name, raw)));
        let port = match port_setting {
            None => DEFAULT_PORT,
            Some((name, raw)) => raw
                .parse()
                .map_err(|_| format!("{name} deve ser uma porta TCP válida: {raw:?}"))?,
        };
        let cors_origins = match value("MONTADOR_CORS_ORIGINS") {
            None => AllowedOrigins::default(),
            Some(raw) => AllowedOrigins::parse(&raw)?,
        };
        let max_concurrent_searches = match value("MONTADOR_MAX_CONCURRENT_SEARCHES") {
            None => DEFAULT_MAX_CONCURRENT_SEARCHES,
            Some(raw) => raw
                .parse()
                .ok()
                .filter(|&searches: &usize| searches > 0)
                .ok_or_else(|| {
                    format!("MONTADOR_MAX_CONCURRENT_SEARCHES deve ser maior que zero: {raw:?}")
                })?,
        };
        // O relógio fixo só existe em binário de teste E2E; em produção a variável não tem efeito.
        #[cfg(feature = "e2e-clock")]
        let clock = match value("MONTADOR_REFERENCE_TIME") {
            None => Clock::System,
            Some(raw) => {
                Clock::Fixed(crate::domain::price::parse_utc_micros(&raw).ok_or_else(|| {
                    format!(
                        "MONTADOR_REFERENCE_TIME deve ser uma data ISO 8601 com timezone: {raw:?}"
                    )
                })?)
            }
        };
        #[cfg(not(feature = "e2e-clock"))]
        let clock = Clock::System;
        Ok(Self {
            catalog_path: value("MONTADOR_CATALOG_PATH")
                .map_or_else(default_catalog_path, PathBuf::from),
            host: value("MONTADOR_HOST").unwrap_or_else(|| DEFAULT_HOST.to_owned()),
            port,
            cors_origins,
            max_concurrent_searches,
            clock,
        })
    }

    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }
}

/// `data/catalog.json` da árvore de código em que o binário foi compilado. Em implantação, defina
/// `MONTADOR_CATALOG_PATH`.
pub fn default_catalog_path() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .unwrap_or(manifest)
        .join("data")
        .join("catalog.json")
}
