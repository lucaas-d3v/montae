//! Importação do catálogo (`data/catalog.json`) para o banco, numa transação só.
//!
//! O banco passa a refletir o arquivo, e importar o mesmo arquivo de novo não muda nenhuma linha.
//! Nada é apagado por engano:
//!
//! - componente que saiu do arquivo vira `discontinued` e continua consultável (RF-22);
//! - oferta que saiu do arquivo só é removida se não tiver histórico (RF-21). Se tiver, a importação
//!   inteira é recusada e nada muda;
//! - lojas nunca são removidas.
//!
//! Cada tabela é gravada com uma única instrução (`UNNEST`), para a importação ser rápida também contra um
//! banco remoto.

use std::collections::{HashMap, HashSet};

use montae_core::catalog::Catalog;
use montae_core::domain::enums::CatalogState;
use montae_core::domain::price::parse_utc_micros;
use sqlx::PgPool;
use time::{Date, OffsetDateTime};

use crate::{DbError, instant, parse_date};

/// O que a importação fez. Uma linha conta como alterada quando qualquer campo dela, ou suas
/// especificações, mudou.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub components_inserted: u64,
    pub components_updated: u64,
    pub components_unchanged: u64,
    pub components_discontinued: u64,
    pub offers_inserted: u64,
    pub offers_updated: u64,
    pub offers_unchanged: u64,
    pub offers_removed: u64,
    pub stores_created: u64,
}

const HISTORY_CONSTRAINTS: [&str; 2] = ["offer_events_offer_id_fkey", "price_points_offer_id_fkey"];

fn invalid(message: impl Into<String>) -> DbError {
    DbError::Catalog(message.into())
}

fn timestamp(text: &str, what: &str) -> Result<OffsetDateTime, DbError> {
    parse_utc_micros(text)
        .and_then(instant)
        .ok_or_else(|| invalid(format!("{what} não é uma data com fuso: {text:?}")))
}

fn position(index: usize) -> Result<i32, DbError> {
    i32::try_from(index).map_err(|_| invalid("catálogo grande demais para importar"))
}

/// Importa um catálogo carregado. Catálogo vazio ou indisponível é recusado: importá-lo descontinuaria
/// tudo.
#[allow(clippy::too_many_lines)]
pub async fn import_catalog(pool: &PgPool, catalog: &Catalog) -> Result<ImportReport, DbError> {
    if catalog.state != CatalogState::Loaded {
        return Err(invalid(format!(
            "só um catálogo carregado, com componentes, pode ser importado; este está {}",
            catalog.state.as_str()
        )));
    }
    let format_version = i32::try_from(catalog.format_version.unwrap_or(1))
        .map_err(|_| invalid("format_version inválida"))?;
    let updated_at = timestamp(
        catalog
            .updated_at
            .as_deref()
            .ok_or_else(|| invalid("o catálogo não informa updated_at"))?,
        "updated_at",
    )?;

    // Colunas dos componentes, na ordem do arquivo.
    let count = catalog.components.len();
    let mut ids = Vec::with_capacity(count);
    let mut positions = Vec::with_capacity(count);
    let mut types = Vec::with_capacity(count);
    let mut names = Vec::with_capacity(count);
    let mut brands = Vec::with_capacity(count);
    let mut platforms = Vec::with_capacity(count);
    let mut sockets = Vec::with_capacity(count);
    let mut notes = Vec::with_capacity(count);
    let mut image_urls = Vec::with_capacity(count);
    let mut image_sources = Vec::with_capacity(count);
    let mut image_dates: Vec<Option<Date>> = Vec::with_capacity(count);
    let mut incoming_specs: HashMap<&str, Vec<(String, String)>> = HashMap::with_capacity(count);
    let mut incoming_conflicts: HashMap<&str, Vec<String>> = HashMap::with_capacity(count);
    for (index, component) in catalog.components.iter().enumerate() {
        ids.push(component.id.clone());
        positions.push(position(index)?);
        types.push(component.component_type.as_str().to_owned());
        names.push(component.name.clone());
        brands.push(component.brand.clone());
        platforms.push(component.platform.as_str().to_owned());
        sockets.push(component.socket.clone());
        notes.push(component.notes.clone());
        image_urls.push(component.image_url.clone());
        image_sources.push(component.image_source_url.clone());
        image_dates.push(match component.image_verified_at.as_deref() {
            None => None,
            Some(text) => Some(parse_date(text).ok_or_else(|| {
                invalid(format!(
                    "image_verified_at inválida em {}: {text:?}",
                    component.id
                ))
            })?),
        });
        incoming_specs.insert(
            &component.id,
            component
                .specs
                .iter()
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect(),
        );
        incoming_conflicts.insert(&component.id, component.spec_conflicts.clone());
    }

    // Colunas das ofertas. Componente, loja e URL identificam a oferta entre importações.
    let offer_count = catalog.prices.len();
    let mut identities = HashSet::with_capacity(offer_count);
    for price in &catalog.prices {
        if !identities.insert((&price.component_id, &price.store, &price.url)) {
            return Err(invalid(format!(
                "duas ofertas com o mesmo componente, loja e URL: {} em {}",
                price.component_id, price.store
            )));
        }
    }
    let mut store_names: Vec<String> = Vec::new();
    for price in &catalog.prices {
        if !store_names.contains(&price.store) {
            store_names.push(price.store.clone());
        }
    }

    let mut report = ImportReport::default();
    let mut tx = pool.begin().await?;

    sqlx::query!(
        "INSERT INTO catalog_info (singleton, format_version, updated_at) VALUES (TRUE, $1, $2) \
         ON CONFLICT (singleton) DO UPDATE \
         SET format_version = EXCLUDED.format_version, updated_at = EXCLUDED.updated_at \
         WHERE (catalog_info.format_version, catalog_info.updated_at) \
               IS DISTINCT FROM (EXCLUDED.format_version, EXCLUDED.updated_at)",
        format_version,
        updated_at,
    )
    .execute(&mut *tx)
    .await?;

    let written = sqlx::query!(
        r#"INSERT INTO components AS c (id, catalog_position, component_type, name, brand, platform,
                                        socket, notes, image_url, image_source_url, image_verified_at)
           SELECT * FROM UNNEST($1::text[], $2::int4[], $3::text[], $4::text[], $5::text[], $6::text[],
                                $7::text[], $8::text[], $9::text[], $10::text[], $11::date[])
           ON CONFLICT (id) DO UPDATE SET
               status = 'active', discontinued_at = NULL, catalog_position = EXCLUDED.catalog_position,
               component_type = EXCLUDED.component_type, name = EXCLUDED.name, brand = EXCLUDED.brand,
               platform = EXCLUDED.platform, socket = EXCLUDED.socket, notes = EXCLUDED.notes,
               image_url = EXCLUDED.image_url, image_source_url = EXCLUDED.image_source_url,
               image_verified_at = EXCLUDED.image_verified_at, updated_at = now()
           WHERE (c.status, c.catalog_position, c.component_type, c.name, c.brand, c.platform, c.socket,
                  c.notes, c.image_url, c.image_source_url, c.image_verified_at)
                 IS DISTINCT FROM
                 ('active', EXCLUDED.catalog_position, EXCLUDED.component_type, EXCLUDED.name,
                  EXCLUDED.brand, EXCLUDED.platform, EXCLUDED.socket, EXCLUDED.notes, EXCLUDED.image_url,
                  EXCLUDED.image_source_url, EXCLUDED.image_verified_at)
           RETURNING c.id, (xmax = 0) AS "inserted!""#,
        &ids,
        &positions,
        &types,
        &names,
        &brands as &[Option<String>],
        &platforms,
        &sockets as &[Option<String>],
        &notes as &[Option<String>],
        &image_urls as &[Option<String>],
        &image_sources as &[Option<String>],
        &image_dates as &[Option<Date>],
    )
    .fetch_all(&mut *tx)
    .await?;
    let inserted: HashSet<String> = written
        .iter()
        .filter(|row| row.inserted)
        .map(|row| row.id.clone())
        .collect();
    let mut updated: HashSet<String> = written
        .iter()
        .filter(|row| !row.inserted)
        .map(|row| row.id.clone())
        .collect();

    // Especificações e conflitos: só os componentes cujas listas mudaram são regravados.
    let mut stored_specs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for row in sqlx::query!(
        "SELECT component_id, key, value FROM component_specs \
         WHERE component_id = ANY($1) ORDER BY component_id, position",
        &ids,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        stored_specs
            .entry(row.component_id)
            .or_default()
            .push((row.key, row.value));
    }
    let mut stored_conflicts: HashMap<String, Vec<String>> = HashMap::new();
    for row in sqlx::query!(
        "SELECT component_id, description FROM component_spec_conflicts \
         WHERE component_id = ANY($1) ORDER BY component_id, position",
        &ids,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        stored_conflicts
            .entry(row.component_id)
            .or_default()
            .push(row.description);
    }
    let empty_specs = Vec::new();
    let empty_conflicts = Vec::new();
    let changed: Vec<String> = ids
        .iter()
        .filter(|id| {
            stored_specs.get(id.as_str()).unwrap_or(&empty_specs) != &incoming_specs[id.as_str()]
                || stored_conflicts
                    .get(id.as_str())
                    .unwrap_or(&empty_conflicts)
                    != &incoming_conflicts[id.as_str()]
        })
        .cloned()
        .collect();
    if !changed.is_empty() {
        let (mut spec_ids, mut spec_positions, mut spec_keys, mut spec_values) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut conflict_ids, mut conflict_positions, mut conflict_texts) =
            (Vec::new(), Vec::new(), Vec::new());
        for id in &changed {
            for (index, (key, value)) in incoming_specs[id.as_str()].iter().enumerate() {
                spec_ids.push(id.clone());
                spec_positions.push(position(index)?);
                spec_keys.push(key.clone());
                spec_values.push(value.clone());
            }
            for (index, text) in incoming_conflicts[id.as_str()].iter().enumerate() {
                conflict_ids.push(id.clone());
                conflict_positions.push(position(index)?);
                conflict_texts.push(text.clone());
            }
        }
        sqlx::query!(
            "DELETE FROM component_specs WHERE component_id = ANY($1)",
            &changed
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "DELETE FROM component_spec_conflicts WHERE component_id = ANY($1)",
            &changed
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO component_specs (component_id, position, key, value) \
             SELECT * FROM UNNEST($1::text[], $2::int4[], $3::text[], $4::text[])",
            &spec_ids,
            &spec_positions,
            &spec_keys,
            &spec_values,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO component_spec_conflicts (component_id, position, description) \
             SELECT * FROM UNNEST($1::text[], $2::int4[], $3::text[])",
            &conflict_ids,
            &conflict_positions,
            &conflict_texts,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE components SET updated_at = now() WHERE id = ANY($1)",
            &changed
        )
        .execute(&mut *tx)
        .await?;
        updated.extend(changed.into_iter().filter(|id| !inserted.contains(id)));
    }

    let discontinued = sqlx::query_scalar!(
        "UPDATE components \
         SET status = 'discontinued', catalog_position = NULL, discontinued_at = now(), \
             updated_at = now() \
         WHERE status = 'active' AND NOT (id = ANY($1)) RETURNING id",
        &ids,
    )
    .fetch_all(&mut *tx)
    .await?;

    report.components_inserted = inserted.len() as u64;
    report.components_updated = updated.len() as u64;
    report.components_unchanged = (count - inserted.len() - updated.len()) as u64;
    report.components_discontinued = discontinued.len() as u64;

    // Lojas: criadas quando aparecem pela primeira vez, nunca removidas.
    report.stores_created = sqlx::query_scalar!(
        "INSERT INTO stores (name) SELECT * FROM UNNEST($1::text[]) \
         ON CONFLICT (name) DO NOTHING RETURNING id",
        &store_names,
    )
    .fetch_all(&mut *tx)
    .await?
    .len() as u64;
    let store_ids: HashMap<String, i64> = sqlx::query!(
        "SELECT id, name FROM stores WHERE name = ANY($1)",
        &store_names
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|row| (row.name, row.id))
    .collect();

    let mut offer_positions = Vec::with_capacity(offer_count);
    let mut offer_components = Vec::with_capacity(offer_count);
    let mut offer_stores = Vec::with_capacity(offer_count);
    let mut cents = Vec::with_capacity(offer_count);
    let mut currencies = Vec::with_capacity(offer_count);
    let mut urls = Vec::with_capacity(offer_count);
    let mut affiliate_urls = Vec::with_capacity(offer_count);
    let mut stock = Vec::with_capacity(offer_count);
    let mut shipping = Vec::with_capacity(offer_count);
    let mut shipping_notes = Vec::with_capacity(offer_count);
    let mut observed = Vec::with_capacity(offer_count);
    let mut origins = Vec::with_capacity(offer_count);
    let mut sources = Vec::with_capacity(offer_count);
    let mut offer_notes = Vec::with_capacity(offer_count);
    for (index, price) in catalog.prices.iter().enumerate() {
        offer_positions.push(position(index)?);
        offer_components.push(price.component_id.clone());
        offer_stores.push(store_ids[&price.store]);
        cents.push(
            i64::try_from(price.price_cents)
                .map_err(|_| invalid(format!("preço grande demais em {}", price.component_id)))?,
        );
        currencies.push(price.currency.as_str().to_owned());
        urls.push(price.url.clone());
        affiliate_urls.push(price.affiliate_url.clone());
        stock.push(price.in_stock);
        shipping.push(price.shipping_available);
        shipping_notes.push(price.shipping_note.clone());
        observed.push(timestamp(
            &price.last_updated_iso8601,
            &format!("observed_at de {}", price.component_id),
        )?);
        origins.push(price.origin.map(|origin| origin.as_str().to_owned()));
        sources.push(price.source.clone());
        offer_notes.push(price.note.clone());
    }

    let offers = sqlx::query!(
        r#"INSERT INTO offers AS o (catalog_position, component_id, store_id, price_cents, currency, url,
                                    affiliate_url, in_stock, shipping_available, shipping_note,
                                    observed_at, origin, source, note)
           SELECT * FROM UNNEST($1::int4[], $2::text[], $3::int8[], $4::int8[], $5::text[], $6::text[],
                                $7::text[], $8::bool[], $9::bool[], $10::text[], $11::timestamptz[],
                                $12::text[], $13::text[], $14::text[])
           ON CONFLICT ON CONSTRAINT offers_identity DO UPDATE SET
               catalog_position = EXCLUDED.catalog_position, price_cents = EXCLUDED.price_cents,
               currency = EXCLUDED.currency, affiliate_url = EXCLUDED.affiliate_url,
               in_stock = EXCLUDED.in_stock, shipping_available = EXCLUDED.shipping_available,
               shipping_note = EXCLUDED.shipping_note, observed_at = EXCLUDED.observed_at,
               origin = EXCLUDED.origin, source = EXCLUDED.source, note = EXCLUDED.note
           WHERE (o.catalog_position, o.price_cents, o.currency, o.affiliate_url, o.in_stock,
                  o.shipping_available, o.shipping_note, o.observed_at, o.origin, o.source, o.note)
                 IS DISTINCT FROM
                 (EXCLUDED.catalog_position, EXCLUDED.price_cents, EXCLUDED.currency,
                  EXCLUDED.affiliate_url, EXCLUDED.in_stock, EXCLUDED.shipping_available,
                  EXCLUDED.shipping_note, EXCLUDED.observed_at, EXCLUDED.origin, EXCLUDED.source,
                  EXCLUDED.note)
           RETURNING (xmax = 0) AS "inserted!""#,
        &offer_positions,
        &offer_components,
        &offer_stores,
        &cents,
        &currencies,
        &urls as &[Option<String>],
        &affiliate_urls as &[Option<String>],
        &stock as &[Option<bool>],
        &shipping as &[Option<bool>],
        &shipping_notes as &[Option<String>],
        &observed,
        &origins as &[Option<String>],
        &sources,
        &offer_notes as &[Option<String>],
    )
    .fetch_all(&mut *tx)
    .await?;
    report.offers_inserted = offers.iter().filter(|row| row.inserted).count() as u64;
    report.offers_updated = offers.len() as u64 - report.offers_inserted;
    report.offers_unchanged = offer_count as u64 - offers.len() as u64;

    let removed = sqlx::query_scalar!(
        "DELETE FROM offers o WHERE NOT EXISTS ( \
             SELECT 1 FROM UNNEST($1::text[], $2::int8[], $3::text[]) AS i(component_id, store_id, url) \
             WHERE i.component_id = o.component_id AND i.store_id = o.store_id \
               AND i.url IS NOT DISTINCT FROM o.url) \
         RETURNING o.id",
        &offer_components,
        &offer_stores,
        &urls as &[Option<String>],
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|error| {
        let constraint = error.as_database_error().and_then(|error| error.constraint());
        if constraint.is_some_and(|name| HISTORY_CONSTRAINTS.contains(&name)) {
            invalid(
                "uma oferta que saiu do arquivo tem histórico, e a importação não apaga histórico \
                 (RF-21); nada foi alterado",
            )
        } else {
            DbError::Sqlx(error)
        }
    })?;
    report.offers_removed = removed.len() as u64;

    tx.commit().await?;
    Ok(report)
}
