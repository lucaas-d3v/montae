//! `montae-db`: migrações, importação e exportação do catálogo no PostgreSQL (M2).
//!
//! A conexão vem de `DATABASE_URL` e nunca é impressa. Até M3 a API não lê do banco: estes comandos
//! servem para preparar e conferir o banco, e para medir o provedor (`probe`).

use std::process::ExitCode;
use std::time::Duration;

use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::catalog::writer::to_canonical_json;
use montae_core::domain::enums::CatalogState;
use montae_db::export::export_catalog;
use montae_db::import::import_catalog;
use montae_db::{migrate, probe};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const USAGE: &str = "uso: montae-db <comando>

  migrate                    aplica as migrações pendentes
  import-catalog <arquivo>   importa um catalog.json (aplica as migrações antes)
  export-catalog [arquivo]   exporta o catálogo; sem arquivo, escreve na saída padrão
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
    PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(30))
        .connect(&database_url()?)
        .await
        .map_err(|error| format!("não foi possível conectar ao banco: {error}"))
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
         descontinuados\n  ofertas: {} novas, {} alteradas, {} iguais, {} removidas\n  lojas novas: {}",
        report.components_inserted,
        report.components_updated,
        report.components_unchanged,
        report.components_discontinued,
        report.offers_inserted,
        report.offers_updated,
        report.offers_unchanged,
        report.offers_removed,
        report.stores_created
    );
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
