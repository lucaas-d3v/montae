//! `montae-db`: migrações, importação e exportação do catálogo no PostgreSQL.
//!
//! A conexão vem de `DATABASE_URL` e nunca é impressa. Com `DATABASE_URL`, a API lê o catálogo publicado
//! do banco; estes comandos preparam, alimentam e conferem o banco, e medem o provedor (`probe`).

use std::process::ExitCode;

use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::catalog::writer::to_canonical_json;
use montae_core::domain::enums::CatalogState;
use montae_db::connect::{PoolLimits, options_from_url};
use montae_db::export::export_catalog;
use montae_db::import::import_catalog;
use montae_db::schema::{SchemaStatus, check_schema};
use montae_db::{migrate, probe};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const USAGE: &str = "uso: montae-db <comando>

  migrate                    aplica as migrações pendentes
  check-schema               confere se o banco tem as migrações deste binário (não grava)
  import-catalog <arquivo>   importa um catalog.json (aplica as migrações antes)
  export-catalog [arquivo]   exporta o catálogo publicado; sem arquivo, escreve na saída padrão
  probe [arquivo]            mede conexão, latência, importação e exportação; grava no banco

A conexão vem de DATABASE_URL.";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: &[String]) -> Result<(), String> {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["migrate"] => {
            let pool = connect().await?;
            migrate(&pool).await.map_err(|error| error.to_string())?;
            println!("Migrações aplicadas.");
            Ok(())
        }
        ["check-schema"] => schema().await,
        ["import-catalog", path] => import(path).await,
        ["export-catalog"] => export(None).await,
        ["export-catalog", path] => export(Some(path)).await,
        ["probe"] => probe::run(&database_url()?, "data/catalog.json").await,
        ["probe", path] => probe::run(&database_url()?, path).await,
        _ => Err(USAGE.to_owned()),
    }
}

fn database_url() -> Result<String, String> {
    std::env::var("DATABASE_URL")
        .ok()
        .filter(|url| !url.is_empty())
        .ok_or_else(|| "defina DATABASE_URL com a conexão do PostgreSQL".to_owned())
}

async fn connect() -> Result<PgPool, String> {
    let limits = PoolLimits::TOOL;
    PgPoolOptions::new()
        .max_connections(limits.max_connections)
        .acquire_timeout(limits.acquire_timeout)
        .idle_timeout(Some(limits.idle_timeout))
        .connect_with(options_from_url(&database_url()?, "montae-db")?)
        .await
        .map_err(|error| format!("não foi possível conectar ao banco: {error}"))
}

async fn schema() -> Result<(), String> {
    let pool = connect().await?;
    match check_schema(&pool)
        .await
        .map_err(|error| error.to_string())?
    {
        SchemaStatus::Current => {
            println!("Esquema em dia com este binário.");
            Ok(())
        }
        SchemaStatus::Ahead { unknown } => {
            println!(
                "Esquema mais novo que este binário (migrações {unknown:?}); a leitura continua valendo."
            );
            Ok(())
        }
        SchemaStatus::Behind { pending } => Err(format!(
            "faltam as migrações {pending:?}: rode montae-db migrate antes de usar este banco"
        )),
        SchemaStatus::Mismatch { versions } => Err(format!(
            "as migrações {versions:?} aplicadas diferem das deste binário ou falharam: não use este banco"
        )),
    }
}

async fn import(path: &str) -> Result<(), String> {
    let catalog = load_catalog_or_unavailable(std::path::Path::new(path))
        .map_err(|error| format!("catálogo inválido: {error}"))?;
    if catalog.state != CatalogState::Loaded {
        return Err(format!("{path}: catálogo {}", catalog.state.as_str()));
    }
    let pool = connect().await?;
    migrate(&pool).await.map_err(|error| error.to_string())?;
    let report = import_catalog(&pool, &catalog)
        .await
        .map_err(|error| error.to_string())?;
    println!(
        "Catálogo importado de {path}:\n  componentes: {} novos, {} alterados, {} iguais, {} \
         descontinuados\n  ofertas: {} novas, {} alteradas, {} iguais, {} removidas (histórico \
         preservado), {} de volta\n  observações: {} com preço suspeito, {} suspeitas encerradas, {} mais \
         antigas que o banco (ignoradas)\n  histórico: {} eventos, {} pontos de preço\n  lojas novas: {}",
        report.components_inserted,
        report.components_updated,
        report.components_unchanged,
        report.components_discontinued,
        report.offers_inserted,
        report.offers_updated,
        report.offers_unchanged,
        report.offers_removed,
        report.offers_restored,
        report.offers_suspected,
        report.offers_resolved,
        report.offers_older,
        report.events_written,
        report.price_points_written,
        report.stores_created
    );
    if report.offers_suspected > 0 {
        println!(
            "Atenção: {} oferta(s) ficaram suspensas por preço suspeito e saíram das recomendações. Confira a \
             página; se o preço estiver certo, registre novas verificações com pelo menos 1 hora entre elas \
             (docs/process/ATUALIZACAO_PRECOS.md).",
            report.offers_suspected
        );
    }
    Ok(())
}

async fn export(path: Option<&str>) -> Result<(), String> {
    let pool = connect().await?;
    let catalog = export_catalog(&pool)
        .await
        .map_err(|error| error.to_string())?;
    let text = to_canonical_json(&catalog);
    match path {
        None => print!("{text}"),
        Some(path) => std::fs::write(path, text)
            .map_err(|error| format!("não foi possível gravar {path}: {error}"))?,
    }
    Ok(())
}
