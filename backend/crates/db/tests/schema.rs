//! Esquema do catálogo no PostgreSQL: as restrições guardam as regras que não podem depender do código
//! que grava. Cada teste recebe um banco novo, já migrado.

use sqlx::PgPool;

fn violated_constraint(error: sqlx::Error) -> String {
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .unwrap_or("nenhuma")
        .to_owned()
}

async fn component(pool: &PgPool, id: &str, position: i32) {
    sqlx::query(
        "INSERT INTO components (id, catalog_position, component_type, name, platform) \
         VALUES ($1, $2, 'cpu', 'CPU de teste', 'unknown')",
    )
    .bind(id)
    .bind(position)
    .execute(pool)
    .await
    .unwrap();
}

async fn store(pool: &PgPool, name: &str) -> i64 {
    sqlx::query_scalar("INSERT INTO stores (name) VALUES ($1) RETURNING id")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

struct Offer<'a> {
    component_id: &'a str,
    store_id: i64,
    price_cents: i64,
    currency: &'a str,
    origin: Option<&'a str>,
}

impl Default for Offer<'_> {
    fn default() -> Self {
        Self {
            component_id: "cpu-a",
            store_id: 0,
            price_cents: 69_999,
            currency: "BRL",
            origin: Some("manual"),
        }
    }
}

async fn insert_offer(pool: &PgPool, offer: Offer<'_>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO offers (catalog_position, component_id, store_id, price_cents, currency, \
         url, observed_at, last_checked_at, origin, source) \
         VALUES (0, $1, $2, $3, $4, 'https://loja.example/cpu-a', now(), now(), $5, \
                 'página do produto') \
         RETURNING id",
    )
    .bind(offer.component_id)
    .bind(offer.store_id)
    .bind(offer.price_cents)
    .bind(offer.currency)
    .bind(offer.origin)
    .fetch_one(pool)
    .await
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn migrations_create_every_catalog_table(pool: PgPool) {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for expected in [
        "catalog_info",
        "components",
        "component_specs",
        "component_spec_conflicts",
        "stores",
        "store_attempts",
        "offers",
        "offer_events",
        "price_points",
    ] {
        assert!(tables.iter().any(|table| table == expected), "{expected}");
    }
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn a_zero_price_is_rejected(pool: PgPool) {
    component(&pool, "cpu-a", 0).await;
    let store_id = store(&pool, "Loja").await;
    let error = insert_offer(
        &pool,
        Offer {
            store_id,
            price_cents: 0,
            ..Offer::default()
        },
    )
    .await
    .unwrap_err();
    assert_eq!(violated_constraint(error), "offers_price_positive");
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn an_unknown_currency_is_rejected(pool: PgPool) {
    component(&pool, "cpu-a", 0).await;
    let store_id = store(&pool, "Loja").await;
    let error = insert_offer(
        &pool,
        Offer {
            store_id,
            currency: "BRX",
            ..Offer::default()
        },
    )
    .await
    .unwrap_err();
    assert_eq!(violated_constraint(error), "offers_currency_known");
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn an_unsupported_origin_is_rejected(pool: PgPool) {
    component(&pool, "cpu-a", 0).await;
    let store_id = store(&pool, "Loja").await;
    let error = insert_offer(
        &pool,
        Offer {
            store_id,
            origin: Some("scraping"),
            ..Offer::default()
        },
    )
    .await
    .unwrap_err();
    assert_eq!(violated_constraint(error), "offers_origin_known");
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn an_offer_needs_an_existing_component_and_store(pool: PgPool) {
    let store_id = store(&pool, "Loja").await;
    let error = insert_offer(
        &pool,
        Offer {
            store_id,
            component_id: "nao-existe",
            ..Offer::default()
        },
    )
    .await
    .unwrap_err();
    assert_eq!(violated_constraint(error), "offers_component_id_fkey");

    component(&pool, "cpu-a", 0).await;
    let error = insert_offer(
        &pool,
        Offer {
            store_id: store_id + 1_000,
            ..Offer::default()
        },
    )
    .await
    .unwrap_err();
    assert_eq!(violated_constraint(error), "offers_store_id_fkey");
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn unknown_stock_and_origin_stay_unknown(pool: PgPool) {
    component(&pool, "cpu-a", 0).await;
    let store_id = store(&pool, "Loja").await;
    let id = insert_offer(
        &pool,
        Offer {
            store_id,
            origin: None,
            ..Offer::default()
        },
    )
    .await
    .unwrap();
    let (in_stock, origin): (Option<bool>, Option<String>) =
        sqlx::query_as("SELECT in_stock, origin FROM offers WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((in_stock, origin), (None, None));
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn history_keeps_its_offer(pool: PgPool) {
    component(&pool, "cpu-a", 0).await;
    let store_id = store(&pool, "Loja").await;
    let id = insert_offer(
        &pool,
        Offer {
            store_id,
            ..Offer::default()
        },
    )
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO offer_events (offer_id, kind, price_cents, occurred_at) \
         VALUES ($1, 'price_changed', 69999, now())",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let error = sqlx::query("DELETE FROM offers WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(violated_constraint(error), "offer_events_offer_id_fkey");
}

#[sqlx::test(migrator = "montae_db::MIGRATOR")]
async fn only_active_components_take_a_catalog_position(pool: PgPool) {
    let error = sqlx::query(
        "INSERT INTO components (id, component_type, name, platform) \
         VALUES ('cpu-sem-posicao', 'cpu', 'CPU', 'unknown')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        violated_constraint(error),
        "components_position_when_active"
    );

    sqlx::query(
        "INSERT INTO components (id, component_type, name, platform, status, discontinued_at) \
         VALUES ('cpu-descontinuada', 'cpu', 'CPU', 'unknown', 'discontinued', now())",
    )
    .execute(&pool)
    .await
    .unwrap();
}
