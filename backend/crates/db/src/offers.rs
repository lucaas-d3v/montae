//! Leitura e gravação das ofertas, das lojas e do histórico, compartilhadas pela importação e pela coleta.
//!
//! Cada gravação vai numa única instrução por tabela (`UNNEST`), para custar o mesmo número de idas ao
//! banco com 1 ou 5.000 ofertas. Quem chama decide a transação.

use std::collections::HashMap;

use montae_core::domain::enums::Currency;
use montae_core::lifecycle::offer::{OfferEvent, OfferState, PricePoint, SuspectPrice};
use montae_core::lifecycle::store::{StoreState, StoreStatus};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::{DbError, instant, micros};

fn corrupt(message: String) -> DbError {
    DbError::Catalog(format!("o banco contém um dado inválido: {message}"))
}

fn timestamp(micros: i64) -> OffsetDateTime {
    instant(micros).expect("instantes do núcleo vêm do banco ou do catálogo validado")
}

/// O que descreve o anúncio e a coleta, fora da observação de preço e estoque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OfferDetails {
    pub affiliate_url: Option<String>,
    pub shipping_available: Option<bool>,
    pub shipping_note: Option<String>,
    pub origin: Option<String>,
    pub source: String,
    pub note: Option<String>,
}

/// Uma linha de `offers`, com o estado no formato do núcleo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OfferRow {
    pub id: i64,
    pub component_id: String,
    pub store_id: i64,
    pub url: Option<String>,
    pub position: Option<i32>,
    pub state: OfferState,
    pub details: OfferDetails,
}

/// Colunas de `offers`, como o sqlx as lê.
pub(crate) struct OfferRecord {
    pub id: i64,
    pub component_id: String,
    pub store_id: i64,
    pub url: Option<String>,
    pub catalog_position: Option<i32>,
    pub price_cents: i64,
    pub currency: String,
    pub in_stock: Option<bool>,
    pub observed_at: OffsetDateTime,
    pub last_checked_at: OffsetDateTime,
    pub removed_at: Option<OffsetDateTime>,
    pub suspect_price_cents: Option<i64>,
    pub suspect_since: Option<OffsetDateTime>,
    pub suspect_checked_at: Option<OffsetDateTime>,
    pub suspect_confirmations: Option<i32>,
    pub affiliate_url: Option<String>,
    pub shipping_available: Option<bool>,
    pub shipping_note: Option<String>,
    pub origin: Option<String>,
    pub source: String,
    pub note: Option<String>,
}

fn cents(value: i64, what: &str) -> Result<u64, DbError> {
    u64::try_from(value)
        .ok()
        .filter(|&cents| cents > 0)
        .ok_or_else(|| corrupt(format!("{what} não positivo: {value}")))
}

impl TryFrom<OfferRecord> for OfferRow {
    type Error = DbError;

    fn try_from(record: OfferRecord) -> Result<Self, DbError> {
        let currency = Currency::parse(&record.currency)
            .ok_or_else(|| corrupt(format!("moeda desconhecida: {:?}", record.currency)))?;
        let suspect = match (
            record.suspect_price_cents,
            record.suspect_since,
            record.suspect_checked_at,
            record.suspect_confirmations,
        ) {
            (None, None, None, None) => None,
            (Some(price), Some(since), Some(checked_at), Some(confirmations)) => {
                Some(SuspectPrice {
                    price_cents: cents(price, "preço suspeito")?,
                    since: micros(since),
                    checked_at: micros(checked_at),
                    confirmations: u32::try_from(confirmations)
                        .map_err(|_| corrupt(format!("confirmações: {confirmations}")))?,
                })
            }
            _ => {
                return Err(corrupt(format!(
                    "suspeita incompleta na oferta {}",
                    record.id
                )));
            }
        };
        Ok(Self {
            id: record.id,
            state: OfferState {
                price_cents: cents(record.price_cents, "preço")?,
                currency,
                in_stock: record.in_stock,
                verified_at: micros(record.observed_at),
                checked_at: micros(record.last_checked_at),
                removed_at: record.removed_at.map(micros),
                suspect,
            },
            component_id: record.component_id,
            store_id: record.store_id,
            url: record.url,
            position: record.catalog_position,
            details: OfferDetails {
                affiliate_url: record.affiliate_url,
                shipping_available: record.shipping_available,
                shipping_note: record.shipping_note,
                origin: record.origin,
                source: record.source,
                note: record.note,
            },
        })
    }
}

/// Colunas de `stores` que decidem a situação das ofertas.
pub(crate) struct StoreRecord {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub consecutive_failures: i32,
    pub suspended_at: Option<OffsetDateTime>,
    pub revalidation_cutoff: Option<OffsetDateTime>,
    pub last_success_at: Option<OffsetDateTime>,
}

impl StoreRecord {
    pub fn state(&self) -> Result<StoreState, DbError> {
        Ok(StoreState {
            status: StoreStatus::parse(&self.status)
                .ok_or_else(|| corrupt(format!("situação de loja: {:?}", self.status)))?,
            consecutive_failures: u32::try_from(self.consecutive_failures)
                .map_err(|_| corrupt(format!("falhas: {}", self.consecutive_failures)))?,
            suspended_at: self.suspended_at.map(micros),
            revalidation_cutoff: self.revalidation_cutoff.map(micros),
            last_success_at: self.last_success_at.map(micros),
        })
    }
}

/// Todas as lojas, por id.
pub(crate) async fn load_stores(
    conn: &mut PgConnection,
) -> Result<HashMap<i64, (String, StoreState)>, DbError> {
    let records = sqlx::query_as!(
        StoreRecord,
        "SELECT id, name, status, consecutive_failures, suspended_at, revalidation_cutoff, \
         last_success_at FROM stores"
    )
    .fetch_all(&mut *conn)
    .await?;
    records
        .into_iter()
        .map(|record| Ok((record.id, (record.name.clone(), record.state()?))))
        .collect()
}

/// Oferta referida numa gravação: já existente, ou a n-ésima de [`Writes::inserts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OfferRef {
    Existing(i64),
    New(usize),
}

/// Oferta nova a inserir.
#[derive(Debug, Clone)]
pub(crate) struct NewOffer {
    pub component_id: String,
    pub store_id: i64,
    pub url: Option<String>,
    pub position: i32,
    pub state: OfferState,
    pub details: OfferDetails,
}

/// O que gravar numa transação: ofertas novas e alteradas, eventos e pontos do histórico.
#[derive(Debug, Default)]
pub(crate) struct Writes {
    pub inserts: Vec<NewOffer>,
    pub updates: Vec<OfferRow>,
    pub events: Vec<(OfferRef, OfferEvent)>,
    pub points: Vec<(OfferRef, PricePoint)>,
    pub attempt_id: Option<i64>,
}

/// Quantas linhas de histórico a gravação acrescentou.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Written {
    pub events: u64,
    pub price_points: u64,
}

fn price(cents: u64) -> i64 {
    i64::try_from(cents).expect("preços do catálogo cabem em BIGINT")
}

impl Writes {
    #[allow(clippy::too_many_lines)]
    pub async fn apply(self, conn: &mut PgConnection) -> Result<Written, DbError> {
        // Ofertas novas primeiro: os eventos e pontos delas precisam do id.
        let mut new_ids = vec![0_i64; self.inserts.len()];
        if !self.inserts.is_empty() {
            let count = self.inserts.len();
            let (mut components, mut stores, mut urls, mut positions) = (
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
            );
            let (mut prices, mut currencies, mut stock, mut verified, mut checked) = (
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
            );
            let (
                mut affiliates,
                mut shipping,
                mut shipping_notes,
                mut origins,
                mut sources,
                mut notes,
            ) = (
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
            );
            for offer in &self.inserts {
                components.push(offer.component_id.clone());
                stores.push(offer.store_id);
                urls.push(offer.url.clone());
                positions.push(offer.position);
                prices.push(price(offer.state.price_cents));
                currencies.push(offer.state.currency.as_str().to_owned());
                stock.push(offer.state.in_stock);
                verified.push(timestamp(offer.state.verified_at));
                checked.push(timestamp(offer.state.checked_at));
                affiliates.push(offer.details.affiliate_url.clone());
                shipping.push(offer.details.shipping_available);
                shipping_notes.push(offer.details.shipping_note.clone());
                origins.push(offer.details.origin.clone());
                sources.push(offer.details.source.clone());
                notes.push(offer.details.note.clone());
            }
            let inserted = sqlx::query!(
                r#"INSERT INTO offers (component_id, store_id, url, catalog_position, price_cents, currency,
                                       in_stock, observed_at, last_checked_at, affiliate_url,
                                       shipping_available, shipping_note, origin, source, note)
                   SELECT * FROM UNNEST($1::text[], $2::int8[], $3::text[], $4::int4[], $5::int8[],
                                        $6::text[], $7::bool[], $8::timestamptz[], $9::timestamptz[],
                                        $10::text[], $11::bool[], $12::text[], $13::text[], $14::text[],
                                        $15::text[])
                   RETURNING id, component_id, store_id, url"#,
                &components,
                &stores,
                &urls as &[Option<String>],
                &positions,
                &prices,
                &currencies,
                &stock as &[Option<bool>],
                &verified,
                &checked,
                &affiliates as &[Option<String>],
                &shipping as &[Option<bool>],
                &shipping_notes as &[Option<String>],
                &origins as &[Option<String>],
                &sources,
                &notes as &[Option<String>],
            )
            .fetch_all(&mut *conn)
            .await?;
            // A identidade (componente, loja, URL) é única: liga cada id devolvido à oferta pedida.
            let by_identity: HashMap<(&str, i64, Option<&str>), usize> = self
                .inserts
                .iter()
                .enumerate()
                .map(|(index, offer)| {
                    (
                        (
                            offer.component_id.as_str(),
                            offer.store_id,
                            offer.url.as_deref(),
                        ),
                        index,
                    )
                })
                .collect();
            for row in &inserted {
                let index =
                    by_identity[&(row.component_id.as_str(), row.store_id, row.url.as_deref())];
                new_ids[index] = row.id;
            }
        }

        if !self.updates.is_empty() {
            let count = self.updates.len();
            let mut ids = Vec::with_capacity(count);
            let mut positions = Vec::with_capacity(count);
            let mut prices = Vec::with_capacity(count);
            let mut stock = Vec::with_capacity(count);
            let mut verified = Vec::with_capacity(count);
            let mut checked = Vec::with_capacity(count);
            let mut removed = Vec::with_capacity(count);
            let mut suspect_prices = Vec::with_capacity(count);
            let mut suspect_since = Vec::with_capacity(count);
            let mut suspect_checked = Vec::with_capacity(count);
            let mut suspect_confirmations = Vec::with_capacity(count);
            let mut affiliates = Vec::with_capacity(count);
            let mut shipping = Vec::with_capacity(count);
            let mut shipping_notes = Vec::with_capacity(count);
            let mut origins = Vec::with_capacity(count);
            let mut sources = Vec::with_capacity(count);
            let mut notes = Vec::with_capacity(count);
            for row in &self.updates {
                let state = &row.state;
                ids.push(row.id);
                positions.push(row.position);
                prices.push(price(state.price_cents));
                stock.push(state.in_stock);
                verified.push(timestamp(state.verified_at));
                checked.push(timestamp(state.checked_at));
                removed.push(state.removed_at.map(timestamp));
                suspect_prices.push(state.suspect.map(|suspect| price(suspect.price_cents)));
                suspect_since.push(state.suspect.map(|suspect| timestamp(suspect.since)));
                suspect_checked.push(state.suspect.map(|suspect| timestamp(suspect.checked_at)));
                suspect_confirmations.push(state.suspect.map(|suspect| {
                    i32::try_from(suspect.confirmations).expect("poucas confirmações")
                }));
                affiliates.push(row.details.affiliate_url.clone());
                shipping.push(row.details.shipping_available);
                shipping_notes.push(row.details.shipping_note.clone());
                origins.push(row.details.origin.clone());
                sources.push(row.details.source.clone());
                notes.push(row.details.note.clone());
            }
            sqlx::query!(
                r#"UPDATE offers AS o SET
                       catalog_position = u.catalog_position, price_cents = u.price_cents,
                       in_stock = u.in_stock, observed_at = u.observed_at,
                       last_checked_at = u.last_checked_at, removed_at = u.removed_at,
                       suspect_price_cents = u.suspect_price_cents, suspect_since = u.suspect_since,
                       suspect_checked_at = u.suspect_checked_at,
                       suspect_confirmations = u.suspect_confirmations, affiliate_url = u.affiliate_url,
                       shipping_available = u.shipping_available, shipping_note = u.shipping_note,
                       origin = u.origin, source = u.source, note = u.note
                   FROM UNNEST($1::int8[], $2::int4[], $3::int8[], $4::bool[], $5::timestamptz[],
                               $6::timestamptz[], $7::timestamptz[], $8::int8[], $9::timestamptz[],
                               $10::timestamptz[], $11::int4[], $12::text[], $13::bool[], $14::text[],
                               $15::text[], $16::text[], $17::text[])
                        AS u(id, catalog_position, price_cents, in_stock, observed_at, last_checked_at,
                             removed_at, suspect_price_cents, suspect_since, suspect_checked_at,
                             suspect_confirmations, affiliate_url, shipping_available, shipping_note,
                             origin, source, note)
                   WHERE o.id = u.id
                     AND (o.catalog_position, o.price_cents, o.in_stock, o.observed_at, o.last_checked_at,
                          o.removed_at, o.suspect_price_cents, o.suspect_since, o.suspect_checked_at,
                          o.suspect_confirmations, o.affiliate_url, o.shipping_available, o.shipping_note,
                          o.origin, o.source, o.note)
                         IS DISTINCT FROM
                         (u.catalog_position, u.price_cents, u.in_stock, u.observed_at, u.last_checked_at,
                          u.removed_at, u.suspect_price_cents, u.suspect_since, u.suspect_checked_at,
                          u.suspect_confirmations, u.affiliate_url, u.shipping_available, u.shipping_note,
                          u.origin, u.source, u.note)"#,
                &ids,
                &positions as &[Option<i32>],
                &prices,
                &stock as &[Option<bool>],
                &verified,
                &checked,
                &removed as &[Option<OffsetDateTime>],
                &suspect_prices as &[Option<i64>],
                &suspect_since as &[Option<OffsetDateTime>],
                &suspect_checked as &[Option<OffsetDateTime>],
                &suspect_confirmations as &[Option<i32>],
                &affiliates as &[Option<String>],
                &shipping as &[Option<bool>],
                &shipping_notes as &[Option<String>],
                &origins as &[Option<String>],
                &sources,
                &notes as &[Option<String>],
            )
            .execute(&mut *conn)
            .await?;
        }

        let resolve = |offer: OfferRef| match offer {
            OfferRef::Existing(id) => id,
            OfferRef::New(index) => new_ids[index],
        };
        let mut written = Written::default();
        if !self.events.is_empty() {
            let count = self.events.len();
            let (mut offers, mut kinds, mut prices, mut times, mut attempts) = (
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
            );
            for (offer, event) in &self.events {
                offers.push(resolve(*offer));
                kinds.push(event.kind.as_str().to_owned());
                prices.push(event.price_cents.map(price));
                times.push(timestamp(event.at));
                attempts.push(self.attempt_id);
            }
            written.events = sqlx::query!(
                "INSERT INTO offer_events (offer_id, kind, price_cents, occurred_at, attempt_id) \
                 SELECT * FROM UNNEST($1::int8[], $2::text[], $3::int8[], $4::timestamptz[], $5::int8[])",
                &offers,
                &kinds,
                &prices as &[Option<i64>],
                &times,
                &attempts as &[Option<i64>],
            )
            .execute(&mut *conn)
            .await?
            .rows_affected();
        }
        if !self.points.is_empty() {
            let count = self.points.len();
            let (mut offers, mut prices, mut times) = (
                Vec::with_capacity(count),
                Vec::with_capacity(count),
                Vec::with_capacity(count),
            );
            for (offer, point) in &self.points {
                offers.push(resolve(*offer));
                prices.push(price(point.price_cents));
                times.push(timestamp(point.at));
            }
            // Dia civil de São Paulo (P-04, `HISTORY_TIME_ZONE`). O primeiro ponto do dia fixa o início; os
            // seguintes só avançam o fim (RF-28).
            written.price_points = sqlx::query!(
                "INSERT INTO price_points AS p \
                     (offer_id, day, first_price_cents, first_at, last_price_cents, last_at) \
                 SELECT n.offer_id, (n.at AT TIME ZONE 'America/Sao_Paulo')::date, n.price_cents, n.at, \
                        n.price_cents, n.at \
                 FROM UNNEST($1::int8[], $2::int8[], $3::timestamptz[]) AS n(offer_id, price_cents, at) \
                 ON CONFLICT (offer_id, day) DO UPDATE \
                 SET last_price_cents = EXCLUDED.last_price_cents, last_at = EXCLUDED.last_at \
                 WHERE p.last_at <= EXCLUDED.last_at",
                &offers,
                &prices,
                &times,
            )
            .execute(&mut *conn)
            .await?
            .rows_affected();
        }
        Ok(written)
    }
}
