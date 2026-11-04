//! Importação do catálogo (`data/catalog.json`) para o banco, numa transação só: ou tudo entra, ou nada
//! muda.
//!
//! Componentes, especificações e lojas passam a refletir o arquivo. Cada oferta do arquivo é uma
//! **observação** feita no seu `observed_at` e passa pelas regras do ciclo de vida
//! (`montae_core::lifecycle::offer::observe`), as mesmas da coleta automática futura:
//!
//! - preço igual não grava ponto; mudança grava evento e ponto do dia (RF-27, RF-28);
//! - esgotar interrompe a linha, voltar a retoma (RF-29, RF-30);
//! - preço suspeito suspende a oferta até ser confirmado (RF-17 a RF-19; limiar provisório de C-05);
//! - observação igual ou mais antiga que a registrada não muda nada: importar o mesmo arquivo de novo, ou
//!   um arquivo exportado antes, é seguro. Mesmo instante com outro preço ou estoque é conflito e recusa a
//!   importação inteira: corrigir um dado exige nova verificação (RF-42);
//! - data no futuro recusa a importação.
//!
//! Nada é apagado:
//!
//! - componente que saiu do arquivo vira `discontinued` e continua consultável (RF-22);
//! - oferta publicada que saiu do arquivo vira `removed`, com o histórico intacto (RF-21, RF-22). Oferta
//!   suspensa ou aguardando validação que não está no arquivo fica como está: um arquivo exportado não a
//!   traz, e reimportá-lo não deve tirá-la do catálogo;
//! - lojas nunca são removidas.
//!
//! Cada tabela é gravada com uma única instrução (`UNNEST`), para a importação ser rápida também contra um
//! banco remoto.

use std::collections::{HashMap, HashSet};

use montae_core::catalog::Catalog;
use montae_core::domain::enums::{CatalogState, OfferOrigin};
use montae_core::domain::price::parse_utc_micros;
use montae_core::lifecycle::offer::{
    Observation, ObservationKind, effective_status, observe, restore, withdraw,
};
use sqlx::PgPool;
use time::{Date, OffsetDateTime};

use crate::offers::{NewOffer, OfferDetails, OfferRecord, OfferRef, OfferRow, Writes, load_stores};
use crate::{DbError, instant, micros, parse_date};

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
    /// Ofertas publicadas que saíram do arquivo: viraram `removed`, com o histórico preservado.
    pub offers_removed: u64,
    /// Ofertas que estavam fora do catálogo e voltaram com o arquivo.
    pub offers_restored: u64,
    /// Observações com preço suspeito: a oferta fica suspensa até a confirmação (RF-17).
    pub offers_suspected: u64,
    /// Suspeitas encerradas: preço normalizado ou confirmado (RF-19).
    pub offers_resolved: u64,
    /// Observações mais antigas que a registrada no banco, ignoradas.
    pub offers_older: u64,
    pub stores_created: u64,
    pub events_written: u64,
    pub price_points_written: u64,
}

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

    // Componente, loja e URL identificam a oferta entre importações.
    let mut identities = HashSet::with_capacity(catalog.prices.len());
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
    // Relógio do banco, o mesmo de toda a transação: data no futuro é medida contra ele.
    let now = micros(
        sqlx::query_scalar!(r#"SELECT now() AS "now!""#)
            .fetch_one(&mut *tx)
            .await?,
    );

    // `updated_at` é a verificação mais recente: um arquivo mais antigo não a faz voltar. A data faz parte
    // do catálogo publicado, então mudá-la também move a revisão.
    sqlx::query!(
        "INSERT INTO catalog_info AS i (singleton, format_version, updated_at) VALUES (TRUE, $1, $2) \
         ON CONFLICT (singleton) DO UPDATE \
         SET format_version = EXCLUDED.format_version, \
             updated_at = GREATEST(i.updated_at, EXCLUDED.updated_at), revision = i.revision + 1 \
         WHERE (i.format_version, i.updated_at) \
               IS DISTINCT FROM (EXCLUDED.format_version, GREATEST(i.updated_at, EXCLUDED.updated_at))",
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
    let stores = load_stores(&mut tx).await?;
    let store_ids: HashMap<&str, i64> = stores
        .iter()
        .map(|(id, (name, _))| (name.as_str(), *id))
        .collect();

    // Ofertas: todas travadas até o fim da transação, para nenhuma gravação concorrente se intercalar.
    let existing: Vec<OfferRow> = sqlx::query_as!(
        OfferRecord,
        "SELECT id, component_id, store_id, url, catalog_position, price_cents, currency, in_stock, \
         observed_at, last_checked_at, removed_at, suspect_price_cents, suspect_since, \
         suspect_checked_at, suspect_confirmations, affiliate_url, shipping_available, shipping_note, \
         origin, source, note \
         FROM offers ORDER BY catalog_position NULLS LAST, id FOR UPDATE"
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(OfferRow::try_from)
    .collect::<Result<_, _>>()?;
    let by_identity: HashMap<(&str, i64, Option<&str>), usize> = existing
        .iter()
        .enumerate()
        .map(|(index, row)| {
            (
                (row.component_id.as_str(), row.store_id, row.url.as_deref()),
                index,
            )
        })
        .collect();

    let mut writes = Writes::default();
    let mut in_file: HashSet<usize> = HashSet::with_capacity(catalog.prices.len());
    let mut updates: Vec<OfferRow> = Vec::new();
    for (index, price) in catalog.prices.iter().enumerate() {
        let store_id = store_ids[price.store.as_str()];
        let describe = || format!("oferta de {} em {}", price.component_id, price.store);
        let observation = Observation {
            price_cents: price.price_cents,
            currency: price.currency,
            in_stock: price.in_stock,
            observed_at: price
                .observed_utc_micros()
                .ok_or_else(|| invalid(format!("observed_at inválida na {}", describe())))?,
        };
        let details = OfferDetails {
            affiliate_url: price.affiliate_url.clone(),
            shipping_available: price.shipping_available,
            shipping_note: price.shipping_note.clone(),
            origin: price.origin.map(|origin| origin.as_str().to_owned()),
            source: price.source.clone(),
            note: price.note.clone(),
        };
        let found = by_identity
            .get(&(price.component_id.as_str(), store_id, price.url.as_deref()))
            .copied();
        let current = found.map(|position| &existing[position]);
        let mut outcome =
            observe(current.map(|row| &row.state), &observation, now).map_err(|error| {
                DbError::Observation {
                    offer: describe(),
                    error,
                }
            })?;
        // Estar no arquivo é estar no catálogo: uma oferta que tinha saído volta agora, mesmo que a
        // verificação do arquivo não seja nova (os dados aceitos continuam os do banco).
        if let Some(back) = restore(&outcome.state, now) {
            outcome.state = back.state;
            outcome.events.extend(back.events);
            outcome.price_point = outcome.price_point.or(back.price_point);
        }
        // A importação é coleta manual (C-02): ela não pode registrar uma verificação nova como se viesse de
        // API ou feed oficial. O arquivo exportado pode trazer essas origens, desde que não traga dado novo.
        if price.origin.is_some_and(OfferOrigin::is_official)
            && !matches!(
                outcome.kind,
                ObservationKind::Repeated | ObservationKind::Older
            )
        {
            return Err(invalid(format!(
                "{}: a importação manual não registra preço de API ou feed (origin {:?}); use \"manual\"",
                describe(),
                price.origin.map(OfferOrigin::as_str).unwrap_or_default()
            )));
        }
        match outcome.kind {
            ObservationKind::Suspected => report.offers_suspected += 1,
            ObservationKind::Resolved => report.offers_resolved += 1,
            ObservationKind::Older => report.offers_older += 1,
            _ => {}
        }
        let Some(row) = current else {
            let reference = OfferRef::New(writes.inserts.len());
            writes.inserts.push(NewOffer {
                component_id: price.component_id.clone(),
                store_id,
                url: price.url.clone(),
                position: position(index)?,
                state: outcome.state,
                details,
            });
            writes
                .events
                .extend(outcome.events.iter().map(|event| (reference, *event)));
            writes
                .points
                .extend(outcome.price_point.map(|point| (reference, point)));
            report.offers_inserted += 1;
            continue;
        };
        in_file.insert(found.expect("existente"));
        if row.state.removed_at.is_some() && outcome.state.removed_at.is_none() {
            report.offers_restored += 1;
        }
        // Os dados descritivos acompanham a observação aceita. Observação mais antiga ou suspeita não os
        // muda; a mesma observação repetida pode corrigir só a descrição (vendedor, nota, frete).
        let keep_details = matches!(
            outcome.kind,
            ObservationKind::Older | ObservationKind::Suspected
        );
        let next = OfferRow {
            position: Some(position(index)?),
            state: outcome.state,
            details: if keep_details {
                row.details.clone()
            } else {
                details
            },
            ..row.clone()
        };
        let reference = OfferRef::Existing(row.id);
        writes
            .events
            .extend(outcome.events.iter().map(|event| (reference, *event)));
        writes
            .points
            .extend(outcome.price_point.map(|point| (reference, point)));
        if next == *row {
            report.offers_unchanged += 1;
        } else {
            report.offers_updated += 1;
            updates.push(next);
        }
    }

    // Ofertas fora do arquivo, na ordem em que estavam.
    let mut next_position = catalog.prices.len();
    for (index, row) in existing.iter().enumerate() {
        if in_file.contains(&index) || row.state.removed_at.is_some() {
            continue;
        }
        let (_, store) = &stores[&row.store_id];
        if effective_status(&row.state, store).is_published() {
            let outcome = withdraw(&row.state, now).expect("oferta publicada está no catálogo");
            writes.events.extend(
                outcome
                    .events
                    .iter()
                    .map(|event| (OfferRef::Existing(row.id), *event)),
            );
            updates.push(OfferRow {
                position: None,
                state: outcome.state,
                ..row.clone()
            });
            report.offers_removed += 1;
        } else {
            // Suspensa ou aguardando validação: continua no catálogo, depois das ofertas do arquivo.
            let kept = OfferRow {
                position: Some(position(next_position)?),
                ..row.clone()
            };
            next_position += 1;
            if kept != *row {
                updates.push(kept);
            }
        }
    }
    writes.updates = updates;
    let history = writes.apply(&mut tx).await?;
    report.events_written = history.events;
    report.price_points_written = history.price_points;

    tx.commit().await?;
    Ok(report)
}
