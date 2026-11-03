//! Configuração por variáveis de ambiente.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::api::cors::AllowedOrigins;
use crate::api::limits::DEFAULT_MAX_CONCURRENT_SEARCHES;
use crate::clock::Clock;
use crate::source::DEFAULT_REFRESH;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8080;

/// Conexões da API com o banco, por padrão: leitura do catálogo e do histórico.
pub const DEFAULT_DB_MAX_CONNECTIONS: u32 = 2;

/// URL de conexão, que inclui a senha: nunca aparece em `Debug` nem em log.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseUrl(String);

impl DatabaseUrl {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for DatabaseUrl {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("DatabaseUrl(<oculta>)")
    }
}

/// Leitura do catálogo pelo banco (M3). Sem ela, a API serve `catalog_path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseConfig {
    pub url: DatabaseUrl,
    /// Intervalo entre verificações da revisão do catálogo, enquanto houver tráfego.
    pub refresh_every: Duration,
    pub max_connections: u32,
}

/// Configuração validada da aplicação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub catalog_path: PathBuf,
    pub host: String,
    pub port: u16,
    pub cors_origins: AllowedOrigins,
    pub max_concurrent_searches: usize,
    pub clock: Clock,
    pub database: Option<DatabaseConfig>,
}

impl Config {
    /// Lê `MONTADOR_CATALOG_PATH`, `MONTADOR_HOST`, `MONTADOR_PORT`, `PORT`, `MONTADOR_CORS_ORIGINS` e
    /// `MONTADOR_MAX_CONCURRENT_SEARCHES`. Com a feature `e2e-clock`, também `MONTADOR_REFERENCE_TIME`.
    /// Valores vazios valem como ausentes. `MONTADOR_PORT` tem precedência sobre `PORT`, a variável
    /// definida por plataformas como o Render.
    ///
    /// Com `DATABASE_URL`, o catálogo vem do banco; `MONTADOR_DB_REFRESH_SECONDS` (padrão 60, de 5 a
    /// 3.600) e `MONTADOR_DB_MAX_CONNECTIONS` (padrão 2, de 1 a 16) ajustam a leitura. A URL é validada ao
    /// conectar (`montae_db::connect`).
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
        let database = match value("DATABASE_URL") {
            None => None,
            Some(url) => {
                let refresh_every = match value("MONTADOR_DB_REFRESH_SECONDS") {
                    None => DEFAULT_REFRESH,
                    Some(raw) => raw
                        .parse::<u64>()
                        .ok()
                        .filter(|seconds| (5..=3_600).contains(seconds))
                        .map(Duration::from_secs)
                        .ok_or_else(|| {
                            format!(
                                "MONTADOR_DB_REFRESH_SECONDS deve ser um número de 5 a 3600: {raw:?}"
                            )
                        })?,
                };
                let max_connections = match value("MONTADOR_DB_MAX_CONNECTIONS") {
                    None => DEFAULT_DB_MAX_CONNECTIONS,
                    Some(raw) => raw
                        .parse::<u32>()
                        .ok()
                        .filter(|connections| (1..=16).contains(connections))
                        .ok_or_else(|| {
                            format!("MONTADOR_DB_MAX_CONNECTIONS deve ser de 1 a 16: {raw:?}")
                        })?,
                };
                Some(DatabaseConfig {
                    url: DatabaseUrl(url),
                    refresh_every,
                    max_connections,
                })
            }
        };
        Ok(Self {
            catalog_path: value("MONTADOR_CATALOG_PATH")
                .map_or_else(default_catalog_path, PathBuf::from),
            host: value("MONTADOR_HOST").unwrap_or_else(|| DEFAULT_HOST.to_owned()),
            port,
            cors_origins,
            max_concurrent_searches,
            clock,
            database,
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
