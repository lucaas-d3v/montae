//! Configuração por variáveis de ambiente.

use std::path::{Path, PathBuf};

use crate::api::cors::AllowedOrigins;
use crate::catalog::{DEFAULT_FRESH_PRICE_DAYS, DEFAULT_MAX_PRICE_AGE_DAYS};

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8080;

/// Configuração validada da aplicação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub catalog_path: PathBuf,
    pub host: String,
    pub port: u16,
    pub cors_origins: AllowedOrigins,
    /// Até esta idade o preço é `fresh` (`MONTADOR_PRICE_FRESH_DAYS`).
    pub fresh_price_days: u32,
    /// Acima desta idade o preço é `stale` (`MONTADOR_PRICE_MAX_AGE_DAYS`).
    pub max_price_age_days: u32,
}

impl Config {
    /// Lê `MONTADOR_CATALOG_PATH`, `MONTADOR_HOST`, `MONTADOR_PORT`, `PORT`, `MONTADOR_CORS_ORIGINS`,
    /// `MONTADOR_PRICE_FRESH_DAYS` e `MONTADOR_PRICE_MAX_AGE_DAYS`. Valores vazios valem como ausentes. `MONTADOR_PORT` tem precedência sobre `PORT`, a variável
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
        let days = |name: &str, default: u32| match value(name) {
            None => Ok(default),
            Some(raw) => raw
                .parse::<u32>()
                .map_err(|_| format!("{name} deve ser um número inteiro de dias: {raw:?}")),
        };
        let fresh_price_days = days("MONTADOR_PRICE_FRESH_DAYS", DEFAULT_FRESH_PRICE_DAYS)?;
        let max_price_age_days = days("MONTADOR_PRICE_MAX_AGE_DAYS", DEFAULT_MAX_PRICE_AGE_DAYS)?;
        if fresh_price_days > max_price_age_days {
            return Err(format!(
                "MONTADOR_PRICE_FRESH_DAYS ({fresh_price_days}) não pode exceder \
                 MONTADOR_PRICE_MAX_AGE_DAYS ({max_price_age_days})"
            ));
        }
        Ok(Self {
            catalog_path: value("MONTADOR_CATALOG_PATH")
                .map_or_else(default_catalog_path, PathBuf::from),
            host: value("MONTADOR_HOST").unwrap_or_else(|| DEFAULT_HOST.to_owned()),
            port,
            cors_origins,
            fresh_price_days,
            max_price_age_days,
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
