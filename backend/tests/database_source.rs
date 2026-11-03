//! Fonte de catálogo pelo banco, sem precisar de um PostgreSQL: banco inacessível na subida, histórico no
//! modo arquivo e as proteções da URL de conexão.

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::{assert_error_shape, get, post_json, standard};
use montador_backend::api::cors::AllowedOrigins;
use montador_backend::api::limits::SearchLimiter;
use montador_backend::api::{build_app, build_app_with_source};
use montador_backend::clock::Clock;
use montador_backend::source::{CatalogSource, DatabaseCatalog};
use montae_db::connect::{PoolLimits, lazy_pool, options_from_url};
use serde_json::json;

#[tokio::test]
async fn an_unreachable_database_at_startup_leaves_the_catalog_unavailable() {
    // Porta local fechada: a conexão é recusada na hora.
    let options =
        options_from_url("postgres://montae:segredo@127.0.0.1:9/montae", "teste").unwrap();
    let pool = lazy_pool(
        options,
        PoolLimits {
            acquire_timeout: Duration::from_millis(500),
            ..PoolLimits::API
        },
    );
    let database =
        DatabaseCatalog::start(pool, Duration::from_secs(3_600), Duration::from_secs(5)).await;
    let app = build_app_with_source(
        CatalogSource::Database(database),
        AllowedOrigins::default(),
        SearchLimiter::default(),
        Clock::System,
    );

    let health = get(&app, "/health").await;
    assert_eq!(health.status, StatusCode::SERVICE_UNAVAILABLE);
    let body = health.json();
    assert_eq!(body["status"], "unavailable");
    assert_eq!(body["source"], "database");
    assert_eq!(body["database"]["state"], "unavailable");
    assert_eq!(body["database"]["last_refresh_at"], serde_json::Value::Null);
    assert_eq!(body["catalog_version"], serde_json::Value::Null);
    // Nada do endereço nem da senha aparece na resposta.
    let text = String::from_utf8_lossy(&health.body).into_owned();
    assert!(
        !text.contains("segredo") && !text.contains("127.0.0.1"),
        "{text}"
    );

    let catalog = get(&app, "/api/v1/catalog/components").await;
    assert_eq!(catalog.status, StatusCode::OK);
    assert_eq!(catalog.json()["catalog"]["state"], "unavailable");

    let recommendation = post_json(
        &app,
        "/api/v1/mount/recommend",
        json!({"budget_cents": 500_000}),
    )
    .await;
    assert_eq!(recommendation.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error_shape(&recommendation.json(), "NO_CONFIG_MATCH");

    let history = get(&app, "/api/v1/catalog/components/cpu-a/price-history").await;
    assert_eq!(history.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error_shape(&history.json(), "HISTORY_UNAVAILABLE");
}

#[tokio::test]
async fn the_file_mode_has_no_price_history() {
    let app = build_app(standard());
    let reply = get(&app, "/api/v1/catalog/components/cpu1/price-history").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    let body = reply.json();
    assert_error_shape(&body, "HISTORY_UNAVAILABLE");
    assert!(body["details"].as_str().unwrap().contains("arquivo"));

    // Só GET, e o caminho precisa de um id.
    let post = post_json(
        &app,
        "/api/v1/catalog/components/cpu1/price-history",
        json!({}),
    )
    .await;
    assert_eq!(post.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(post.headers["allow"], "GET");
    for path in [
        "/api/v1/catalog/components//price-history",
        "/api/v1/catalog/components/a/b/price-history",
    ] {
        assert_eq!(
            get(&app, path).await.status,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    // Barra final redireciona, como nas outras rotas.
    let slash = get(&app, "/api/v1/catalog/components/cpu1/price-history/").await;
    assert_eq!(slash.status, StatusCode::TEMPORARY_REDIRECT);
}

#[test]
fn a_remote_database_requires_tls() {
    for url in [
        "postgres://u:segredo@db.example.com/montae",
        "postgres://u:segredo@db.example.com/montae?sslmode=prefer",
        "postgres://u:segredo@db.example.com/montae?sslmode=disable",
        "postgres://u:segredo@db.example.com/montae?sslmode=allow",
    ] {
        let error = options_from_url(url, "teste").unwrap_err();
        assert!(error.contains("sslmode=require"), "{error}");
        assert!(
            !error.contains("segredo") && !error.contains("db.example.com"),
            "{error}"
        );
    }
    for url in [
        "postgres://u:p@db.example.com/montae?sslmode=require",
        "postgres://u:p@db.example.com/montae?sslmode=verify-full",
        "postgres://u:p@127.0.0.1:55432/montae",
        "postgres://u:p@localhost/montae",
        "postgres://u:p@[::1]/montae",
    ] {
        assert!(options_from_url(url, "teste").is_ok(), "{url}");
    }
}

#[test]
fn the_supabase_transaction_pooler_is_refused() {
    let error = options_from_url(
        "postgres://u.ref:p@aws-0-us-east-1.pooler.supabase.com:6543/postgres?sslmode=require",
        "teste",
    )
    .unwrap_err();
    assert!(error.contains("5432"), "{error}");
    // O modo sessão, na 5432, é aceito.
    assert!(
        options_from_url(
            "postgres://u.ref:p@aws-0-us-east-1.pooler.supabase.com:5432/postgres?sslmode=require",
            "teste",
        )
        .is_ok()
    );
}

#[test]
fn an_invalid_url_is_reported_without_echoing_it() {
    let error = options_from_url("mysql://u:segredo@host/db", "teste");
    // O sqlx aceita qualquer esquema na URL; o que não pode passar é a URL aparecer no erro.
    if let Err(error) = error {
        assert!(!error.contains("segredo"), "{error}");
    }
    let error = options_from_url("isto não é url", "teste").unwrap_err();
    assert!(!error.contains("isto não é url"), "{error}");
}

#[test]
fn the_application_name_identifies_the_process() {
    let options = options_from_url("postgres://u:p@localhost/montae", "montae-api").unwrap();
    assert_eq!(options.get_application_name(), Some("montae-api"));
    let named = options_from_url(
        "postgres://u:p@localhost/montae?application_name=outro",
        "montae-api",
    )
    .unwrap();
    assert_eq!(named.get_application_name(), Some("outro"));
}
