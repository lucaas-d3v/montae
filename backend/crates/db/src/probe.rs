//! Sonda de provedor (RF-73): mede, contra o banco de `DATABASE_URL`, o que o comparativo entre Neon e
//! Supabase precisa (`docs/db/PROVEDOR_BANCO.md`).
//!
//! **Grava no banco apontado:** aplica as migrações e importa o catálogo. Use um projeto criado para o
//! teste. A URL nunca é impressa; do host, só os dois últimos rótulos, para identificar o provedor.

use std::time::{Duration, Instant};

use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::catalog::writer::to_canonical_json;
use sqlx::postgres::PgPoolOptions;
use sqlx::{ConnectOptions, PgPool};

use crate::connect::options_from_url;
use crate::export::export_catalog;
use crate::import::import_catalog;
use crate::migrate;
use crate::published::{current_revision, load_published};

/// Quantas consultas mínimas medem a latência.
pub const PING_SAMPLES: usize = 20;

/// Medições de uma execução da sonda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurements {
    pub provider_host: String,
    pub server_version: String,
    pub max_connections: String,
    pub first_connection: Duration,
    pub pings: Vec<Duration>,
    pub migrate: Duration,
    pub import: Duration,
    pub export: Duration,
    /// Carga do catálogo publicado, o que a API faz ao subir e a cada revisão nova (M3).
    pub published_load: Duration,
    /// Consulta da revisão, o que a API faz a cada 60 s enquanto há tráfego.
    pub revision_check: Duration,
    pub round_trip_identical: bool,
    pub database_bytes: i64,
}

/// Percentil pelo método do posto mais próximo; `None` sem amostras.
pub fn percentile(samples: &[Duration], percent: u32) -> Option<Duration> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let rank = (usize::try_from(percent).unwrap_or(100) * sorted.len()).div_ceil(100);
    Some(sorted[rank.clamp(1, sorted.len()) - 1])
}

fn millis(duration: Duration) -> String {
    format!("{:.1} ms", duration.as_secs_f64() * 1_000.0)
}

/// Só os dois últimos rótulos do host (`neon.tech`, `supabase.com`): identifica o provedor sem expor o
/// projeto.
pub fn provider_of(host: &str) -> String {
    if host.parse::<std::net::IpAddr>().is_ok() {
        return "endereço IP".to_owned();
    }
    let labels: Vec<&str> = host.rsplit('.').take(2).collect();
    labels.into_iter().rev().collect::<Vec<_>>().join(".")
}

/// Relatório em Markdown, pronto para colar no comparativo.
pub fn report(measured: &Measurements) -> String {
    let ping = |percent| percentile(&measured.pings, percent).map_or("—".to_owned(), millis);
    format!(
        "| Medida | Valor |\n| --- | --- |\n\
         | Provedor (domínio) | {} |\n\
         | Versão do PostgreSQL | {} |\n\
         | max_connections | {} |\n\
         | Primeira conexão | {} |\n\
         | Latência de `SELECT 1` ({} amostras) | p50 {} · p95 {} · máx. {} |\n\
         | Migrações | {} |\n\
         | Importação do catálogo | {} |\n\
         | Exportação do catálogo | {} |\n\
         | Carga do catálogo publicado (API) | {} |\n\
         | Consulta da revisão (API, a cada 60 s) | {} |\n\
         | Ida e volta | {} |\n\
         | Tamanho do banco | {:.1} MB |\n",
        measured.provider_host,
        measured.server_version,
        measured.max_connections,
        millis(measured.first_connection),
        measured.pings.len(),
        ping(50),
        ping(95),
        ping(100),
        millis(measured.migrate),
        millis(measured.import),
        millis(measured.export),
        millis(measured.published_load),
        millis(measured.revision_check),
        if measured.round_trip_identical {
            "idêntica ao arquivo"
        } else {
            "DIFERENTE do arquivo"
        },
        measured.database_bytes as f64 / 1_000_000.0,
    )
}

async fn measure(
    pool: &PgPool,
    provider_host: String,
    first_connection: Duration,
    path: &str,
) -> Result<Measurements, String> {
    let fail = |error: &dyn std::fmt::Display| error.to_string();
    let catalog = load_catalog_or_unavailable(std::path::Path::new(path))
        .map_err(|error| format!("catálogo inválido: {error}"))?;
    let file = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;

    let server_version: String = sqlx::query_scalar("SHOW server_version")
        .fetch_one(pool)
        .await
        .map_err(|error| fail(&error))?;
    let max_connections: String = sqlx::query_scalar("SHOW max_connections")
        .fetch_one(pool)
        .await
        .map_err(|error| fail(&error))?;

    let mut pings = Vec::with_capacity(PING_SAMPLES);
    for _ in 0..PING_SAMPLES {
        let started = Instant::now();
        sqlx::query("SELECT 1")
            .execute(pool)
            .await
            .map_err(|error| fail(&error))?;
        pings.push(started.elapsed());
    }

    let started = Instant::now();
    migrate(pool).await.map_err(|error| fail(&error))?;
    let migrate = started.elapsed();

    let started = Instant::now();
    import_catalog(pool, &catalog)
        .await
        .map_err(|error| fail(&error))?;
    let import = started.elapsed();

    let started = Instant::now();
    let exported = export_catalog(pool).await.map_err(|error| fail(&error))?;
    let export = started.elapsed();

    let started = Instant::now();
    load_published(pool).await.map_err(|error| fail(&error))?;
    let published_load = started.elapsed();

    let started = Instant::now();
    current_revision(pool).await.map_err(|error| fail(&error))?;
    let revision_check = started.elapsed();

    let database_bytes: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(pool)
        .await
        .map_err(|error| fail(&error))?;

    Ok(Measurements {
        provider_host,
        server_version,
        max_connections,
        first_connection,
        pings,
        migrate,
        import,
        export,
        published_load,
        revision_check,
        round_trip_identical: to_canonical_json(&exported) == file,
        database_bytes,
    })
}

/// Executa a sonda e imprime o relatório.
pub async fn run(url: &str, catalog_path: &str) -> Result<(), String> {
    let options = options_from_url(url, "montae-probe")?;
    let provider_host = provider_of(options.get_host());
    let started = Instant::now();
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(60))
        .connect_with(options.disable_statement_logging())
        .await
        .map_err(|error| format!("não foi possível conectar ao banco: {error}"))?;
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .map_err(|error| error.to_string())?;
    let first_connection = started.elapsed();

    let measured = measure(&pool, provider_host, first_connection, catalog_path).await?;
    print!("{}", report(&measured));
    if measured.round_trip_identical {
        Ok(())
    } else {
        Err("a exportação não reproduziu o arquivo importado".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let samples: Vec<Duration> = [5, 1, 4, 2, 3].into_iter().map(ms).collect();
        assert_eq!(percentile(&samples, 50), Some(ms(3)));
        assert_eq!(percentile(&samples, 95), Some(ms(5)));
        assert_eq!(percentile(&samples, 100), Some(ms(5)));
        assert_eq!(percentile(&samples, 0), Some(ms(1)));
        assert_eq!(percentile(&[], 50), None);
    }

    #[test]
    fn only_the_provider_domain_is_shown() {
        assert_eq!(
            provider_of("ep-cool-darkness-123456.us-east-2.aws.neon.tech"),
            "neon.tech"
        );
        assert_eq!(
            provider_of("aws-0-sa-east-1.pooler.supabase.com"),
            "supabase.com"
        );
        assert_eq!(provider_of("127.0.0.1"), "endereço IP");
        assert_eq!(provider_of("localhost"), "localhost");
    }

    #[test]
    fn the_report_lists_every_measure() {
        let report = report(&Measurements {
            provider_host: "neon.tech".to_owned(),
            server_version: "17.6".to_owned(),
            max_connections: "104".to_owned(),
            first_connection: ms(850),
            pings: vec![ms(2), ms(3), ms(40)],
            migrate: ms(120),
            import: ms(300),
            export: ms(90),
            published_load: ms(70),
            revision_check: ms(4),
            round_trip_identical: true,
            database_bytes: 9_000_000,
        });
        for expected in [
            "| Provedor (domínio) | neon.tech |",
            "| Versão do PostgreSQL | 17.6 |",
            "| Primeira conexão | 850.0 ms |",
            "p50 3.0 ms · p95 40.0 ms · máx. 40.0 ms",
            "| Carga do catálogo publicado (API) | 70.0 ms |",
            "| Consulta da revisão (API, a cada 60 s) | 4.0 ms |",
            "| Ida e volta | idêntica ao arquivo |",
            "| Tamanho do banco | 9.0 MB |",
        ] {
            assert!(report.contains(expected), "{expected}\n{report}");
        }
    }
}
