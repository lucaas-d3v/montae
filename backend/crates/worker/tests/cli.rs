//! O binário `montae-worker`: sem fonte autorizada, ele não liga coleta nenhuma, e o relatório de situação
//! acusa fila atrasada e worker parado.

use std::process::{Command, Output};

use sqlx::PgPool;

fn url_of(pool: &PgPool) -> String {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let database = pool.connect_options().get_database().unwrap().to_owned();
    let (prefix, _) = base.rsplit_once('/').unwrap();
    format!("{prefix}/{database}")
}

fn worker(url: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_montae-worker"))
        .args(args)
        .env("DATABASE_URL", url)
        .env("RUST_LOG", "warn")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn no_source_is_authorized_and_none_can_be_assigned(pool: PgPool) {
    sqlx::query("INSERT INTO stores (name) VALUES ('KaBuM!')")
        .execute(&pool)
        .await
        .unwrap();
    let url = url_of(&pool);
    let adapters = worker(&url, &["adapters"]);
    assert!(adapters.status.success());
    assert!(text(&adapters.stdout).contains("Nenhum adaptador autorizado"));

    // Ligar a coleta exige um adaptador autorizado neste binário: não há nenhum.
    let assign = worker(&url, &["assign", "KaBuM!", "awin-kabum"]);
    assert!(!assign.status.success());
    assert!(
        text(&assign.stderr).contains("não está autorizado"),
        "{}",
        text(&assign.stderr)
    );
    let adapter: Option<String> = sqlx::query_scalar("SELECT adapter FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(adapter, None);

    // Um ciclo sem fonte autorizada não coleta nada e registra que rodou.
    let run = worker(&url, &["run"]);
    assert!(run.status.success(), "{}", text(&run.stderr));
    assert!(
        text(&run.stdout).contains("0 tentativa(s)"),
        "{}",
        text(&run.stdout)
    );
    let status = worker(&url, &["status"]);
    assert!(status.status.success());
    assert!(text(&status.stdout).contains("sem coleta automática"));

    // A URL de conexão nunca aparece na saída.
    for output in [&adapters, &assign, &run, &status] {
        assert!(!text(&output.stdout).contains(&url) && !text(&output.stderr).contains(&url));
    }
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn the_status_fails_when_the_queue_is_late_or_the_worker_is_gone(pool: PgPool) {
    sqlx::query(
        "INSERT INTO stores (name, adapter, next_attempt_at) \
         VALUES ('Loja', 'feed-teste', now() - interval '3 hours')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let status = worker(&url_of(&pool), &["status"]);
    assert_eq!(status.status.code(), Some(1));
    let out = text(&status.stdout);
    assert!(out.contains("Worker: nunca rodou"), "{out}");
    assert!(out.contains("atraso da fila: 180 min"), "{out}");
}

#[test]
fn an_unknown_command_shows_the_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_montae-worker"))
        .arg("nada")
        .env("RUST_LOG", "error")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("uso: montae-worker"));
}
