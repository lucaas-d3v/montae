//! A API lendo o PostgreSQL de verdade (M3; RF-89, PT-03, CA-07). Exige DATABASE_URL e a feature
//! `db-tests` (`make db-test`); cada teste recebe um banco novo, migrado.
//!
//! O relógio da API fica fixo em 02/11/2026 00:00 UTC, para a validade dos preços do catálogo real não
//! depender da data em que o teste roda. As observações gravadas ficam antes do relógio do banco.
#![cfg(feature = "db-tests")]

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use common::{get, post_json};
use montador_backend::api::build_app_with_source;
use montador_backend::api::cors::AllowedOrigins;
use montador_backend::api::limits::SearchLimiter;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::clock::Clock;
use montador_backend::domain::enums::Currency;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::lifecycle::offer::Observation;
use montador_backend::source::{CatalogSource, DatabaseCatalog};
use montae_db::MIGRATOR;
use montae_db::import::import_catalog;
use montae_db::lifecycle::record_observation;
use serde_json::{Value, json};
use sqlx::PgPool;

const FIRST: &str = "cpu-intel-xeon-e5-2650-v4";
const RECOMMEND: &str = "/api/v1/mount/recommend";

fn at(text: &str) -> i64 {
    parse_utc_micros(text).unwrap()
}

fn clock() -> Clock {
    Clock::Fixed(at("2026-11-02T00:00:00Z"))
}

async fn imported(pool: &PgPool) {
    let catalog = load_catalog_or_unavailable(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/catalog.json"),
    )
    .unwrap();
    import_catalog(pool, &catalog).await.unwrap();
}

async fn app_over(pool: &PgPool, refresh: Duration) -> (Router, Arc<DatabaseCatalog>) {
    let database = DatabaseCatalog::start(pool.clone(), refresh, Duration::from_secs(10)).await;
    let app = build_app_with_source(
        CatalogSource::Database(Arc::clone(&database)),
        AllowedOrigins::default(),
        SearchLimiter::default(),
        clock(),
    );
    (app, database)
}

async fn first_offer(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT id FROM offers WHERE component_id = $1")
        .bind(FIRST)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn price_of(catalog: &Value, component_id: &str) -> Value {
    catalog["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == component_id)
        .unwrap()["price_cents"]
        .clone()
}

async fn observe(pool: &PgPool, offer: i64, price_cents: u64, observed_at: &str) {
    record_observation(
        pool,
        offer,
        &Observation {
            price_cents,
            currency: Currency::Brl,
            in_stock: Some(true),
            observed_at: at(observed_at),
        },
        None,
    )
    .await
    .unwrap();
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_api_serves_the_published_catalog_of_the_database(pool: PgPool) {
    imported(&pool).await;
    let (app, _) = app_over(&pool, Duration::from_secs(60)).await;

    let health = get(&app, "/health").await;
    assert_eq!(health.status, StatusCode::OK);
    let body = health.json();
    // Em 02/11/2026 as 11 ofertas da Amazon (verificadas em 25/10) já passaram de 7 dias: a validade
    // continua julgada pelo relógio, como no modo arquivo.
    assert_eq!(body["status"], "degraded");
    assert_eq!(body["prices"]["stale"], 11);
    assert_eq!(body["source"], "database");
    assert_eq!(body["database"]["state"], "ready");
    assert_eq!(body["database"]["refresh_seconds"], 60);
    assert!(body["catalog_version"].as_i64().unwrap() >= 1);
    assert_eq!(body["prices"]["total"], 37);

    let catalog = get(&app, "/api/v1/catalog/components").await.json();
    assert_eq!(catalog["catalog"]["component_count"], 163);
    assert_eq!(catalog["catalog_version"], body["catalog_version"]);
    assert_eq!(price_of(&catalog, FIRST), 69_999);

    let recommendation = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000})).await;
    assert_eq!(recommendation.status, StatusCode::OK);
    assert_eq!(
        recommendation.json()["catalog_version"],
        body["catalog_version"]
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_committed_change_reaches_the_api_without_a_restart(pool: PgPool) {
    imported(&pool).await;
    let (app, _) = app_over(&pool, Duration::from_millis(100)).await;
    let before = get(&app, "/api/v1/catalog/components").await.json();
    assert_eq!(price_of(&before, FIRST), 69_999);

    observe(
        &pool,
        first_offer(&pool).await,
        66_999,
        "2026-11-01T20:00:00Z",
    )
    .await;
    // Com tráfego, a próxima verificação vê a revisão nova e troca o catálogo.
    let mut seen = before.clone();
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        seen = get(&app, "/api/v1/catalog/components").await.json();
        if price_of(&seen, FIRST) == 66_999 {
            break;
        }
    }
    assert_eq!(price_of(&seen, FIRST), 66_999);
    assert!(seen["catalog_version"].as_i64() > before["catalog_version"].as_i64());
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn without_traffic_the_database_is_not_queried(pool: PgPool) {
    imported(&pool).await;
    let (app, database) = app_over(&pool, Duration::from_millis(50)).await;
    let loaded = database.snapshot().version;

    observe(
        &pool,
        first_offer(&pool).await,
        66_999,
        "2026-11-01T20:00:00Z",
    )
    .await;
    // `/health` não conta como tráfego: o catálogo em memória continua o mesmo.
    for _ in 0..6 {
        assert_eq!(get(&app, "/health").await.status, StatusCode::OK);
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    assert_eq!(database.snapshot().version, loaded);

    // Uma visita ao catálogo é tráfego: a verificação seguinte recarrega.
    get(&app, "/api/v1/catalog/components").await;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if database.snapshot().version != loaded {
            break;
        }
    }
    assert_ne!(database.snapshot().version, loaded);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn concurrent_searches_never_mix_two_catalogs(pool: PgPool) {
    imported(&pool).await;
    let (app, database) = app_over(&pool, Duration::from_secs(3_600)).await;
    let offer = first_offer(&pool).await;

    // Cada revisão publicada tem um único preço da primeira oferta.
    let mut expected = std::collections::HashMap::new();
    expected.insert(database.snapshot().version.unwrap(), 69_999_u64);

    let readers: Vec<_> = (0..100)
        .map(|index| {
            let app = app.clone();
            tokio::spawn(async move {
                if index % 4 == 0 {
                    let reply =
                        post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000})).await;
                    assert_eq!(reply.status, StatusCode::OK);
                    (reply.json()["catalog_version"].as_i64().unwrap(), None)
                } else {
                    let body = get(&app, "/api/v1/catalog/components").await.json();
                    (
                        body["catalog_version"].as_i64().unwrap(),
                        price_of(&body, FIRST).as_u64(),
                    )
                }
            })
        })
        .collect();
    for (step, price) in [66_999_u64, 68_999, 67_999, 69_499].into_iter().enumerate() {
        observe(&pool, offer, price, &format!("2026-11-01T2{step}:00:00Z")).await;
        database.refresh().await.unwrap();
        expected.insert(database.snapshot().version.unwrap(), price);
    }
    for reader in readers {
        let (version, price) = reader.await.unwrap();
        let known = expected.get(&version);
        assert!(known.is_some(), "revisão {version} nunca foi publicada");
        if let Some(price) = price {
            assert_eq!(Some(&price), known, "revisão {version}");
        }
    }
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_database_outage_keeps_the_last_catalog_online(pool: PgPool) {
    imported(&pool).await;
    let (app, database) = app_over(&pool, Duration::from_secs(3_600)).await;
    let version = database.snapshot().version;
    pool.close().await;

    assert!(database.refresh().await.is_err());
    // O último catálogo continua no ar; `/health` avisa, sem consultar o banco.
    let health = get(&app, "/health").await;
    assert_eq!(health.status, StatusCode::OK);
    let body = health.json();
    assert_eq!(body["status"], "degraded");
    assert_eq!(body["database"]["state"], "unavailable");
    assert_eq!(body["catalog_version"].as_i64(), version);
    let catalog = get(&app, "/api/v1/catalog/components").await;
    assert_eq!(catalog.status, StatusCode::OK);
    assert_eq!(price_of(&catalog.json(), FIRST), 69_999);
    let recommendation = post_json(&app, RECOMMEND, json!({"budget_cents": 1_000_000})).await;
    assert_eq!(recommendation.status, StatusCode::OK);
}

#[sqlx::test(migrations = false)]
async fn a_database_without_the_migrations_is_not_read(pool: PgPool) {
    MIGRATOR.run_to(20_261_102_120_000, &pool).await.unwrap();
    let (app, _) = app_over(&pool, Duration::from_secs(3_600)).await;
    let health = get(&app, "/health").await;
    assert_eq!(health.status, StatusCode::SERVICE_UNAVAILABLE);
    let body = health.json();
    assert_eq!(body["database"]["state"], "schema_outdated");
    assert_eq!(body["catalog_state"], "unavailable");
}

// ---- Histórico público (RF-20, RF-22 a RF-26)

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_price_history_is_public_and_follows_the_period(pool: PgPool) {
    imported(&pool).await;
    let offer = first_offer(&pool).await;
    observe(&pool, offer, 66_999, "2026-11-01T15:00:00Z").await;
    let (app, _) = app_over(&pool, Duration::from_secs(3_600)).await;

    let path = format!("/api/v1/catalog/components/{FIRST}/price-history");
    let reply = get(&app, &path).await;
    assert_eq!(reply.status, StatusCode::OK);
    let body = reply.json();
    assert_eq!(body["component_id"], FIRST);
    assert_eq!(body["component_status"], "active");
    assert_eq!(body["period"], "30d");
    assert_eq!(body["currency"], "BRL");
    assert_eq!(body["from"], "2026-10-03T00:00:00Z");
    assert_eq!(body["to"], "2026-11-02T00:00:00Z");
    assert_eq!(body["lowest_price_cents"], 66_999);
    assert_eq!(body["highest_price_cents"], 69_999);
    assert_eq!(
        body["lowest_series"],
        json!([
            {"at": "2026-11-01T13:45:17Z", "price_cents": 69_999},
            {"at": "2026-11-01T15:00:00Z", "price_cents": 66_999},
            {"at": "2026-11-02T00:00:00Z", "price_cents": 66_999},
        ])
    );
    let offers = body["offers"].as_array().unwrap();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0]["store"], "KaBuM!");
    assert_eq!(offers[0]["status"], "active");
    assert_eq!(offers[0]["status_reason"], Value::Null);
    assert_eq!(offers[0]["last_verified_at"], "2026-11-01T15:00:00Z");
    assert!(body["catalog_version"].as_i64().unwrap() >= 1);

    let all = get(&app, &format!("{path}?period=all")).await.json();
    assert_eq!(all["from"], Value::Null);
    // Outra moeda: nenhuma oferta, sem converter nada.
    let usd = get(&app, &format!("{path}?currency=USD")).await.json();
    assert_eq!(usd["offers"], json!([]));
    assert_eq!(usd["lowest_price_cents"], Value::Null);

    for invalid in ["period=1y", "currency=BTC"] {
        let reply = get(&app, &format!("{path}?{invalid}")).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
        assert_eq!(reply.json()["error_code"], "VALIDATION_ERROR");
    }
    let unknown = get(&app, "/api/v1/catalog/components/nao-existe/price-history").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.json()["message"], "Componente não encontrado.");
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_cached_history_survives_a_database_outage(pool: PgPool) {
    imported(&pool).await;
    let other: String =
        sqlx::query_scalar("SELECT component_id FROM offers WHERE component_id <> $1 LIMIT 1")
            .bind(FIRST)
            .fetch_one(&pool)
            .await
            .unwrap();
    let (app, _) = app_over(&pool, Duration::from_secs(3_600)).await;
    let path = format!("/api/v1/catalog/components/{FIRST}/price-history");
    assert_eq!(get(&app, &path).await.status, StatusCode::OK);
    pool.close().await;
    // Já em memória para esta revisão: responde sem o banco.
    assert_eq!(get(&app, &path).await.status, StatusCode::OK);
    // Outro componente, conhecido mas fora do cache, precisaria do banco.
    let other = get(
        &app,
        &format!("/api/v1/catalog/components/{other}/price-history"),
    )
    .await;
    assert_eq!(other.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(other.json()["error_code"], "HISTORY_UNAVAILABLE");
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_discontinued_component_keeps_a_public_history(pool: PgPool) {
    imported(&pool).await;
    sqlx::query(
        "UPDATE components SET status = 'discontinued', catalog_position = NULL, \
         discontinued_at = now() WHERE id = $1",
    )
    .bind(FIRST)
    .execute(&pool)
    .await
    .unwrap();
    let (app, _) = app_over(&pool, Duration::from_secs(3_600)).await;
    let catalog = get(&app, "/api/v1/catalog/components").await.json();
    assert!(
        catalog["components"]
            .as_array()
            .unwrap()
            .iter()
            .all(|component| component["id"] != FIRST)
    );
    let reply = get(
        &app,
        &format!("/api/v1/catalog/components/{FIRST}/price-history"),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["component_status"], "discontinued");
}
