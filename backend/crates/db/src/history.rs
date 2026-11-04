//! Leitura do histórico de preços de um componente, ativo ou descontinuado (RF-21 a RF-23, PT-07).
//!
//! Devolve os fatos gravados de cada oferta, inclusive as que saíram do catálogo; as séries do gráfico
//! saem de `montae_core::lifecycle::history::build`, a mesma regra para qualquer consumidor.

use montae_core::domain::enums::Currency;
use montae_core::lifecycle::history::{DayPoint, HistoryEvent, OfferHistory};
use montae_core::lifecycle::offer::{EffectiveStatus, OfferEventKind, effective_status};
use sqlx::PgPool;

use crate::offers::{OfferRecord, OfferRow, load_stores};
use crate::published::ComponentStatus;
use crate::{DbError, micros};

/// Histórico de uma oferta, com o que identifica a loja e a situação atual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferHistoryData {
    pub store: String,
    pub url: Option<String>,
    pub currency: Currency,
    pub status: EffectiveStatus,
    pub history: OfferHistory,
}

/// Histórico gravado de um componente, lido num instante único.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentHistoryData {
    pub status: ComponentStatus,
    /// Revisão do catálogo no instante da leitura.
    pub revision: i64,
    /// Na ordem do catálogo; as que saíram, depois.
    pub offers: Vec<OfferHistoryData>,
}

fn cents(value: i64) -> Result<u64, DbError> {
    u64::try_from(value)
        .map_err(|_| DbError::Catalog(format!("preço negativo no histórico: {value}")))
}

/// Histórico do componente; `None` se ele nunca existiu no catálogo.
pub async fn load_component_history(
    pool: &PgPool,
    component_id: &str,
) -> Result<Option<ComponentHistoryData>, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SET LOCAL statement_timeout = '10s'")
        .execute(&mut *tx)
        .await?;
    let Some(status) =
        sqlx::query_scalar!("SELECT status FROM components WHERE id = $1", component_id)
            .fetch_optional(&mut *tx)
            .await?
    else {
        return Ok(None);
    };
    let status = match status.as_str() {
        "active" => ComponentStatus::Active,
        "discontinued" => ComponentStatus::Discontinued,
        other => {
            return Err(DbError::Catalog(format!(
                "situação de componente desconhecida: {other:?}"
            )));
        }
    };
    let revision = sqlx::query_scalar!("SELECT revision FROM catalog_info")
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(0);
    let stores = load_stores(&mut tx).await?;
    let offers: Vec<OfferRow> = sqlx::query_as!(
        OfferRecord,
        "SELECT id, component_id, store_id, url, catalog_position, price_cents, currency, in_stock, \
         observed_at, last_checked_at, removed_at, suspect_price_cents, suspect_since, \
         suspect_checked_at, suspect_confirmations, affiliate_url, shipping_available, shipping_note, \
         origin, source, note \
         FROM offers WHERE component_id = $1 ORDER BY catalog_position NULLS LAST, id",
        component_id
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(OfferRow::try_from)
    .collect::<Result<_, _>>()?;
    let ids: Vec<i64> = offers.iter().map(|offer| offer.id).collect();
    let points = sqlx::query!(
        "SELECT offer_id, first_price_cents, first_at, last_price_cents, last_at FROM price_points \
         WHERE offer_id = ANY($1) ORDER BY offer_id, day",
        &ids
    )
    .fetch_all(&mut *tx)
    .await?;
    let events = sqlx::query!(
        "SELECT offer_id, kind, price_cents, occurred_at FROM offer_events \
         WHERE offer_id = ANY($1) ORDER BY offer_id, occurred_at, id",
        &ids
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut out = Vec::with_capacity(offers.len());
    for offer in offers {
        let (store, store_state) = stores
            .get(&offer.store_id)
            .ok_or_else(|| DbError::Catalog(format!("oferta {} sem loja no banco", offer.id)))?;
        let mut day_points = Vec::new();
        for point in points.iter().filter(|point| point.offer_id == offer.id) {
            day_points.push(DayPoint {
                first_price_cents: cents(point.first_price_cents)?,
                first_at: micros(point.first_at),
                last_price_cents: cents(point.last_price_cents)?,
                last_at: micros(point.last_at),
            });
        }
        let mut offer_events = Vec::new();
        for event in events.iter().filter(|event| event.offer_id == offer.id) {
            offer_events.push(HistoryEvent {
                kind: OfferEventKind::parse(&event.kind).ok_or_else(|| {
                    DbError::Catalog(format!("evento desconhecido: {:?}", event.kind))
                })?,
                price_cents: event.price_cents.map(cents).transpose()?,
                at: micros(event.occurred_at),
            });
        }
        let effective = effective_status(&offer.state, store_state);
        out.push(OfferHistoryData {
            store: store.clone(),
            url: offer.url,
            currency: offer.state.currency,
            status: effective,
            history: OfferHistory {
                points: day_points,
                events: offer_events,
                status: effective.status,
                verified_at: offer.state.verified_at,
                price_cents: offer.state.price_cents,
                in_stock: offer.state.in_stock,
                origin: offer
                    .details
                    .origin
                    .as_deref()
                    .and_then(montae_core::domain::enums::OfferOrigin::parse),
            },
        });
    }
    Ok(Some(ComponentHistoryData {
        status,
        revision,
        offers: out,
    }))
}
