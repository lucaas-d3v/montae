//! Exportação do catálogo do banco para o formato de `data/catalog.json`.
//!
//! Só componentes ativos saem, na ordem do catálogo. Datas saem em UTC (`Z`), com fração de segundo só
//! quando houver: o banco guarda o instante, não o fuso em que ele foi escrito. O catálogo versionado já
//! usa esse formato, então ele volta byte a byte.

use std::collections::HashMap;

use montae_core::catalog::{Catalog, CatalogParts};
use montae_core::domain::component::Component;
use montae_core::domain::enums::{CatalogState, ComponentType, Currency, OfferOrigin, Platform};
use montae_core::domain::price::PriceRecord;
use sqlx::PgPool;

use crate::{DbError, date_text, time_text};

fn parsed<T>(value: &str, parse: fn(&str) -> Option<T>, what: &str) -> Result<T, DbError> {
    parse(value).ok_or_else(|| DbError::Catalog(format!("{what} desconhecido no banco: {value:?}")))
}

/// Lê o catálogo atual numa transação só de leitura, para que componentes e ofertas sejam do mesmo instante.
pub async fn export_catalog(pool: &PgPool) -> Result<Catalog, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;

    let info = sqlx::query!("SELECT format_version, updated_at FROM catalog_info")
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            DbError::Catalog(
                "o banco não tem catálogo importado; rode import-catalog antes".to_owned(),
            )
        })?;

    let mut specs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for row in sqlx::query!(
        "SELECT s.component_id, s.key, s.value FROM component_specs s \
         JOIN components c ON c.id = s.component_id \
         WHERE c.status = 'active' ORDER BY s.component_id, s.position"
    )
    .fetch_all(&mut *tx)
    .await?
    {
        specs
            .entry(row.component_id)
            .or_default()
            .push((row.key, row.value));
    }

    let mut conflicts: HashMap<String, Vec<String>> = HashMap::new();
    for row in sqlx::query!(
        "SELECT f.component_id, f.description FROM component_spec_conflicts f \
         JOIN components c ON c.id = f.component_id \
         WHERE c.status = 'active' ORDER BY f.component_id, f.position"
    )
    .fetch_all(&mut *tx)
    .await?
    {
        conflicts
            .entry(row.component_id)
            .or_default()
            .push(row.description);
    }

    let component_rows = sqlx::query!(
        "SELECT id, component_type, name, brand, platform, socket, notes, image_url, \
         image_source_url, image_verified_at \
         FROM components WHERE status = 'active' ORDER BY catalog_position"
    )
    .fetch_all(&mut *tx)
    .await?;

    let price_rows = sqlx::query!(
        r#"SELECT o.component_id, s.name AS "store!", o.price_cents, o.currency, o.url,
                  o.affiliate_url, o.in_stock, o.shipping_available, o.shipping_note, o.observed_at,
                  o.origin, o.source, o.note
           FROM offers o JOIN stores s ON s.id = o.store_id
           ORDER BY o.catalog_position"#
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut components = Vec::with_capacity(component_rows.len());
    for row in component_rows {
        components.push(Component {
            component_type: parsed(&row.component_type, ComponentType::parse, "tipo")?,
            platform: parsed(&row.platform, Platform::parse, "plataforma")?,
            specs: specs
                .remove(&row.id)
                .unwrap_or_default()
                .into_iter()
                .collect(),
            spec_conflicts: conflicts.remove(&row.id).unwrap_or_default(),
            name: row.name,
            brand: row.brand,
            socket: row.socket,
            notes: row.notes,
            image_url: row.image_url,
            image_source_url: row.image_source_url,
            image_verified_at: row.image_verified_at.map(date_text),
            id: row.id,
        });
    }

    let mut prices = Vec::with_capacity(price_rows.len());
    for row in price_rows {
        let cents = u64::try_from(row.price_cents).map_err(|_| {
            DbError::Catalog(format!("preço negativo no banco: {}", row.price_cents))
        })?;
        let mut price = PriceRecord::new(
            row.component_id,
            row.store,
            cents,
            parsed(&row.currency, Currency::parse, "moeda")?,
            time_text(row.observed_at),
            row.source,
        );
        price.url = row.url;
        price.affiliate_url = row.affiliate_url;
        price.in_stock = row.in_stock;
        price.shipping_available = row.shipping_available;
        price.shipping_note = row.shipping_note;
        price.origin = match row.origin.as_deref() {
            None => None,
            Some(origin) => Some(parsed(origin, OfferOrigin::parse, "origem")?),
        };
        price.note = row.note;
        prices.push(price);
    }

    let format_version = u32::try_from(info.format_version)
        .map_err(|_| DbError::Catalog("format_version inválida no banco".to_owned()))?;
    let (state, explanation) = if components.is_empty() {
        (
            CatalogState::Empty,
            Some("O catálogo foi carregado, mas não contém componentes nem preços.".to_owned()),
        )
    } else {
        (CatalogState::Loaded, None)
    };
    Catalog::new(CatalogParts {
        components,
        prices,
        format_version: Some(format_version),
        updated_at: Some(time_text(info.updated_at)),
        state,
        explanation,
        ..CatalogParts::default()
    })
    .map_err(|error| DbError::Catalog(format!("o banco contém um catálogo inválido: {error}")))
}
