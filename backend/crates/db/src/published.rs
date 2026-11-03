//! Catálogo publicado: o que a API serve e o motor recomenda, lido do banco num instante único.
//!
//! Entram os componentes ativos e, deles, só as ofertas `active` pela precedência do núcleo
//! (`montae_core::lifecycle::offer::effective_status`). Oferta suspensa, aguardando validação ou fora do
//! catálogo não chega à API nem ao motor: assim, nenhuma delas aparece como válida nem como disponível
//! (RF-17, RF-39, RF-81). A validade pelo tempo e o estoque continuam com o motor, como no arquivo.

use std::collections::HashMap;

use montae_core::catalog::{Catalog, CatalogParts};
use montae_core::domain::component::Component;
use montae_core::domain::enums::{CatalogState, ComponentType, OfferOrigin, Platform};
use montae_core::domain::price::PriceRecord;
use montae_core::lifecycle::offer::effective_status;
use sqlx::{PgConnection, PgPool};

use crate::offers::{OfferRecord, OfferRow, load_stores};
use crate::{DbError, date_text, time_text};

/// Prazo de cada leitura do catálogo; uma consulta presa não segura a conexão da API.
const READ_TIMEOUT: &str = "SET LOCAL statement_timeout = '20s'";

fn parsed<T>(value: &str, parse: fn(&str) -> Option<T>, what: &str) -> Result<T, DbError> {
    parse(value).ok_or_else(|| DbError::Catalog(format!("{what} desconhecido no banco: {value:?}")))
}

/// Situação de um componente com histórico consultável.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentStatus {
    Active,
    /// Saiu do catálogo; continua consultável (RF-22).
    Discontinued,
}

impl ComponentStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Discontinued => "discontinued",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "discontinued" => Some(Self::Discontinued),
            _ => None,
        }
    }
}

/// Catálogo publicado e o que a API precisa saber sobre ele.
#[derive(Debug)]
pub struct PublishedCatalog {
    pub catalog: Catalog,
    /// Revisão lida junto com o catálogo; `0` quando o banco ainda não tem catálogo importado.
    pub revision: i64,
    /// Todo componente conhecido, ativo ou descontinuado: o histórico de qualquer um é público (RF-23).
    pub components: HashMap<String, ComponentStatus>,
}

/// Revisão atual do catálogo, para saber se vale recarregar. Uma consulta mínima.
pub async fn current_revision(pool: &PgPool) -> Result<i64, DbError> {
    let revision = sqlx::query_scalar!("SELECT revision FROM catalog_info")
        .fetch_optional(pool)
        .await?;
    Ok(revision.unwrap_or(0))
}

/// Lê o catálogo publicado numa transação só de leitura, para que componentes, ofertas, lojas e revisão
/// sejam do mesmo instante.
pub async fn load_published(pool: &PgPool) -> Result<PublishedCatalog, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    sqlx::query(READ_TIMEOUT).execute(&mut *tx).await?;
    let published = read(&mut tx).await?;
    tx.commit().await?;
    Ok(published)
}

#[allow(clippy::too_many_lines)]
async fn read(conn: &mut PgConnection) -> Result<PublishedCatalog, DbError> {
    let components: HashMap<String, ComponentStatus> =
        sqlx::query!("SELECT id, status FROM components")
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|row| {
                Ok((
                    row.id,
                    parsed(
                        &row.status,
                        ComponentStatus::parse,
                        "situação de componente",
                    )?,
                ))
            })
            .collect::<Result<_, DbError>>()?;

    let Some(info) = sqlx::query!("SELECT format_version, updated_at, revision FROM catalog_info")
        .fetch_optional(&mut *conn)
        .await?
    else {
        return Ok(PublishedCatalog {
            catalog: Catalog::empty(Some(
                "O banco ainda não tem catálogo: importe um com montae-db import-catalog.",
            )),
            revision: 0,
            components,
        });
    };

    let mut specs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for row in sqlx::query!(
        "SELECT s.component_id, s.key, s.value FROM component_specs s \
         JOIN components c ON c.id = s.component_id \
         WHERE c.status = 'active' ORDER BY s.component_id, s.position"
    )
    .fetch_all(&mut *conn)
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
    .fetch_all(&mut *conn)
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
    .fetch_all(&mut *conn)
    .await?;

    let stores = load_stores(&mut *conn).await?;
    let offer_records = sqlx::query_as!(
        OfferRecord,
        r#"SELECT o.id, o.component_id, o.store_id, o.url, o.catalog_position, o.price_cents, o.currency,
                  o.in_stock, o.observed_at, o.last_checked_at, o.removed_at, o.suspect_price_cents,
                  o.suspect_since, o.suspect_checked_at, o.suspect_confirmations, o.affiliate_url,
                  o.shipping_available, o.shipping_note, o.origin, o.source, o.note
           FROM offers o JOIN components c ON c.id = o.component_id
           WHERE o.removed_at IS NULL AND c.status = 'active'
           ORDER BY o.catalog_position"#
    )
    .fetch_all(&mut *conn)
    .await?;

    let mut built = Vec::with_capacity(component_rows.len());
    for row in component_rows {
        built.push(Component {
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

    let mut prices = Vec::with_capacity(offer_records.len());
    for record in offer_records {
        let offer = OfferRow::try_from(record)?;
        let (store_name, store) = stores
            .get(&offer.store_id)
            .ok_or_else(|| DbError::Catalog(format!("oferta {} sem loja no banco", offer.id)))?;
        if !effective_status(&offer.state, store).is_published() {
            continue;
        }
        let mut price = PriceRecord::new(
            offer.component_id,
            store_name.clone(),
            offer.state.price_cents,
            offer.state.currency,
            time_text(crate::instant(offer.state.verified_at).expect("instante do banco")),
            offer.details.source,
        );
        price.url = offer.url;
        price.affiliate_url = offer.details.affiliate_url;
        price.in_stock = offer.state.in_stock;
        price.shipping_available = offer.details.shipping_available;
        price.shipping_note = offer.details.shipping_note;
        price.origin = match offer.details.origin.as_deref() {
            None => None,
            Some(origin) => Some(parsed(origin, OfferOrigin::parse, "origem")?),
        };
        price.note = offer.details.note;
        prices.push(price);
    }

    let format_version = u32::try_from(info.format_version)
        .map_err(|_| DbError::Catalog("format_version inválida no banco".to_owned()))?;
    let (state, explanation) = if built.is_empty() {
        (
            CatalogState::Empty,
            Some("O catálogo foi carregado, mas não contém componentes nem preços.".to_owned()),
        )
    } else {
        (CatalogState::Loaded, None)
    };
    let catalog = Catalog::new(CatalogParts {
        components: built,
        prices,
        format_version: Some(format_version),
        updated_at: Some(time_text(info.updated_at)),
        state,
        explanation,
        ..CatalogParts::default()
    })
    .map_err(|error| DbError::Catalog(format!("o banco contém um catálogo inválido: {error}")))?;
    Ok(PublishedCatalog {
        catalog,
        revision: info.revision,
        components,
    })
}
