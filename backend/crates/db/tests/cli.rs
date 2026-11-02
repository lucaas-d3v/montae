//! O binário `montae-db` de ponta a ponta: migrar, importar o catálogo real e exportá-lo de volta.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sqlx::PgPool;

fn real_catalog_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/catalog.json")
}

/// URL do banco de teste criado por `#[sqlx::test]`, a partir de DATABASE_URL.
fn url_of(pool: &PgPool) -> String {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let database = pool
        .connect_options()
        .get_database()
        .expect("nome do banco")
        .to_owned();
    let (prefix, _) = base.rsplit_once('/').expect("URL com nome de banco");
    format!("{prefix}/{database}")
}

fn montae_db(url: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_montae-db"))
        .args(args)
        .env("DATABASE_URL", url)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[sqlx::test(migrations = false)]
async fn import_and_export_reproduce_the_catalog_file(pool: PgPool) {
    let url = url_of(&pool);
    let migrate = montae_db(&url, &["migrate"]);
    assert!(migrate.status.success(), "{}", text(&migrate.stderr));

    let path = real_catalog_path();
    let import = montae_db(&url, &["import-catalog", path.to_str().unwrap()]);
    assert!(import.status.success(), "{}", text(&import.stderr));
    assert!(
        text(&import.stdout).contains("163 novos"),
        "{}",
        text(&import.stdout)
    );

    let export = montae_db(&url, &["export-catalog"]);
    assert!(export.status.success(), "{}", text(&export.stderr));
    assert_eq!(
        text(&export.stdout),
        std::fs::read_to_string(&path).unwrap()
    );

    // A URL de conexão nunca aparece na saída.
    for output in [&migrate, &import, &export] {
        assert!(!text(&output.stdout).contains(&url) && !text(&output.stderr).contains(&url));
    }
}

#[test]
fn without_database_url_it_explains_what_is_missing() {
    let output = Command::new(env!("CARGO_BIN_EXE_montae-db"))
        .arg("migrate")
        .env_remove("DATABASE_URL")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("DATABASE_URL"));
}

#[test]
fn an_unknown_command_shows_the_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_montae-db"))
        .arg("apagar-tudo")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("uso: montae-db"));
}

#[sqlx::test(migrations = false)]
async fn the_probe_measures_and_confirms_the_round_trip(pool: PgPool) {
    let url = url_of(&pool);
    let path = real_catalog_path();
    let probe = montae_db(&url, &["probe", path.to_str().unwrap()]);
    let report = text(&probe.stdout);
    assert!(probe.status.success(), "{}{}", report, text(&probe.stderr));
    assert!(
        report.contains("| Ida e volta | idêntica ao arquivo |"),
        "{report}"
    );
    assert!(
        report.contains("| Provedor (domínio) | endereço IP |"),
        "{report}"
    );
    assert!(!report.contains(&url));
}
