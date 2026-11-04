//! Gravações da coleta: cada observação é um commit curto, com a oferta, os eventos e o ponto do dia
//! juntos (RF-89, PT-03). A API vê a mudança na próxima verificação da revisão, nunca um estado pela
//! metade. A fila e o lease do worker ficam em [`crate::queue`].

use montae_core::domain::enums::OfferOrigin;
use montae_core::lifecycle::offer::{
    Observation, ObservationKind, OfferStatus, SuspectPolicy, effective_status, observe_with,
    withdraw,
};
use montae_core::lifecycle::store::{
    AttemptOutcome, StoreState, after_attempt, after_revalidation,
};
use sqlx::{PgConnection, PgPool};

use crate::offers::{OfferRecord, OfferRef, OfferRow, StoreRecord, Writes};
use crate::{DbError, instant, micros};

pub(crate) async fn now(conn: &mut PgConnection) -> Result<i64, DbError> {
    Ok(micros(
        sqlx::query_scalar!(r#"SELECT now() AS "now!""#)
            .fetch_one(&mut *conn)
            .await?,
    ))
}

async fn offer_for_update(conn: &mut PgConnection, offer_id: i64) -> Result<OfferRow, DbError> {
    let record = sqlx::query_as!(
        OfferRecord,
        "SELECT id, component_id, store_id, url, catalog_position, price_cents, currency, in_stock, \
         observed_at, last_checked_at, removed_at, suspect_price_cents, suspect_since, \
         suspect_checked_at, suspect_confirmations, affiliate_url, shipping_available, shipping_note, \
         origin, source, note \
         FROM offers WHERE id = $1 FOR UPDATE",
        offer_id
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| DbError::Catalog(format!("oferta {offer_id} não existe")))?;
    OfferRow::try_from(record)
}

async fn next_position(conn: &mut PgConnection) -> Result<i32, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COALESCE(max(catalog_position) + 1, 0) AS "position!" FROM offers"#
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Como gravar uma observação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recording {
    /// Tentativa de coleta que leu a observação (RF-79).
    pub attempt_id: Option<i64>,
    /// Origem da fonte. Quando a observação é aceita, ela passa a ser a origem da oferta; `None` mantém a
    /// que estava.
    pub origin: Option<OfferOrigin>,
    /// Limiar de preço suspeito (provisório, C-05).
    pub policy: SuspectPolicy,
}

impl Default for Recording {
    fn default() -> Self {
        Self {
            attempt_id: None,
            origin: None,
            policy: SuspectPolicy::PROVISIONAL,
        }
    }
}

/// Aplica uma observação a uma oferta existente, numa transação própria. `attempt_id` liga os eventos à
/// tentativa de coleta (RF-79).
pub async fn record_observation(
    pool: &PgPool,
    offer_id: i64,
    observation: &Observation,
    attempt_id: Option<i64>,
) -> Result<ObservationKind, DbError> {
    Ok(record_observation_with(
        pool,
        offer_id,
        observation,
        &Recording {
            attempt_id,
            ..Recording::default()
        },
    )
    .await?
    .kind)
}

/// O que a gravação fez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recorded {
    pub kind: ObservationKind,
    /// Última verificação aceita antes desta observação: diz se a oferta aguardava validação.
    pub previous_verified_at: i64,
}

/// Como [`record_observation`], com a origem da fonte e o limiar dados. A oferta fica travada até o
/// commit: duas cópias da mesma observação, em paralelo, são aplicadas uma vez só.
pub async fn record_observation_with(
    pool: &PgPool,
    offer_id: i64,
    observation: &Observation,
    recording: &Recording,
) -> Result<Recorded, DbError> {
    let mut tx = pool.begin().await?;
    let clock = now(&mut tx).await?;
    let row = offer_for_update(&mut tx, offer_id).await?;
    let outcome =
        observe_with(&recording.policy, Some(&row.state), observation, clock).map_err(|error| {
            DbError::Observation {
                offer: format!("oferta {offer_id}"),
                error,
            }
        })?;
    let accepted = matches!(
        outcome.kind,
        ObservationKind::Unchanged | ObservationKind::Changed | ObservationKind::Resolved
    );
    let mut next = OfferRow {
        state: outcome.state,
        ..row.clone()
    };
    // A origem acompanha o dado aceito: um preço lido do feed oficial deixa de ser "coleta manual".
    if accepted && let Some(origin) = recording.origin {
        next.details.origin = Some(origin.as_str().to_owned());
    }
    // Uma oferta que volta ao catálogo precisa de posição de novo.
    if next.position.is_none() && next.state.removed_at.is_none() {
        next.position = Some(next_position(&mut tx).await?);
    }
    let reference = OfferRef::Existing(offer_id);
    let writes = Writes {
        updates: if next == row { Vec::new() } else { vec![next] },
        events: outcome
            .events
            .iter()
            .map(|event| (reference, *event))
            .collect(),
        points: outcome
            .price_point
            .map(|point| (reference, point))
            .into_iter()
            .collect(),
        attempt_id: recording.attempt_id,
        ..Writes::default()
    };
    writes.apply(&mut tx).await?;
    if accepted {
        // A data do catálogo é a da verificação aceita mais recente.
        sqlx::query!(
            "UPDATE catalog_info SET updated_at = $1 WHERE updated_at < $1",
            instant(outcome.state.verified_at).expect("instante do banco"),
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Recorded {
        kind: outcome.kind,
        previous_verified_at: row.state.verified_at,
    })
}

/// Tira a oferta do catálogo, com o histórico preservado (RF-22). `false` se ela já estava fora.
pub async fn withdraw_offer(pool: &PgPool, offer_id: i64) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    let clock = now(&mut tx).await?;
    let row = offer_for_update(&mut tx, offer_id).await?;
    let Some(outcome) = withdraw(&row.state, clock) else {
        return Ok(false);
    };
    Writes {
        updates: vec![OfferRow {
            position: None,
            state: outcome.state,
            ..row
        }],
        events: outcome
            .events
            .iter()
            .map(|event| (OfferRef::Existing(offer_id), *event))
            .collect(),
        ..Writes::default()
    }
    .apply(&mut tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Abre uma tentativa de coleta da loja (RF-79), fora da fila. O worker usa [`crate::queue::claim_next`].
pub async fn start_attempt(pool: &PgPool, store_id: i64) -> Result<i64, DbError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO store_attempts (store_id, started_at) VALUES ($1, now()) RETURNING id",
        store_id
    )
    .fetch_one(pool)
    .await?)
}

/// Contagens de uma tentativa encerrada (RF-79).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AttemptReport {
    /// Itens lidos da fonte.
    pub offers_read: u32,
    /// Ofertas com preço, estoque ou situação alterados.
    pub offers_updated: u32,
    /// Ofertas confirmadas pela fonte, alteradas ou não.
    pub offers_verified: u32,
    /// Itens recusados na validação, com motivo em `collection_issues`.
    pub offers_rejected: u32,
    /// Observações com preço suspeito (C-05, provisório).
    pub offers_suspected: u32,
    /// Ofertas que voltaram: suspeita encerrada (RF-19).
    pub offers_reactivated: u32,
    /// Ofertas pedidas que a fonte não trouxe (RF-16).
    pub offers_not_found: u32,
    /// Itens da fonte sem oferta correspondente no catálogo.
    pub offers_unmatched: u32,
    /// Tipo da falha, quando houver; o detalhe não deve conter credencial nem URL privada.
    pub error_kind: Option<String>,
    pub error_detail: Option<String>,
}

pub(crate) fn count(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Encerra a tentativa e aplica o resultado à loja na mesma transação: falhas seguidas suspendem a loja
/// (RF-37), sucesso depois da suspensão abre a revalidação (RF-38, RF-39), e a recuperação termina quando
/// nenhuma oferta aguarda validação (RF-40). Devolve o novo estado da loja. Não agenda a próxima
/// tentativa; o worker usa [`crate::queue::finish`].
pub async fn finish_attempt(
    pool: &PgPool,
    attempt_id: i64,
    outcome: AttemptOutcome,
    report: &AttemptReport,
) -> Result<StoreState, DbError> {
    let mut tx = pool.begin().await?;
    let clock = now(&mut tx).await?;
    let store_id = sqlx::query_scalar!(
        "UPDATE store_attempts SET finished_at = now(), outcome = $2, offers_read = $3, \
         offers_updated = $4, error_kind = $5, error_detail = $6 \
         WHERE id = $1 AND outcome = 'running' RETURNING store_id",
        attempt_id,
        outcome.as_str(),
        count(report.offers_read),
        count(report.offers_updated),
        report.error_kind.as_deref(),
        report.error_detail.as_deref(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        DbError::Catalog(format!(
            "a tentativa {attempt_id} não existe ou já foi encerrada"
        ))
    })?;
    let record = store_for_update(&mut tx, store_id).await?;
    let state = settle_store(&mut tx, store_id, &record.state()?, outcome, clock).await?;
    write_store_state(&mut tx, store_id, &state).await?;
    tx.commit().await?;
    Ok(state)
}

pub(crate) async fn store_for_update(
    conn: &mut PgConnection,
    store_id: i64,
) -> Result<StoreRecord, DbError> {
    Ok(sqlx::query_as!(
        StoreRecord,
        "SELECT id, name, status, consecutive_failures, suspended_at, revalidation_cutoff, \
         last_success_at FROM stores WHERE id = $1 FOR UPDATE",
        store_id
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Grava a situação da loja, só se ela mudou: mudar a situação move a revisão do catálogo.
pub(crate) async fn write_store_state(
    conn: &mut PgConnection,
    store_id: i64,
    state: &StoreState,
) -> Result<(), DbError> {
    let timestamp = |micros: Option<i64>| micros.map(|at| instant(at).expect("instante do banco"));
    sqlx::query!(
        "UPDATE stores SET status = $2, consecutive_failures = $3, suspended_at = $4, \
         revalidation_cutoff = $5, last_success_at = $6 \
         WHERE id = $1 AND (status, consecutive_failures, suspended_at, revalidation_cutoff, \
                            last_success_at) IS DISTINCT FROM ($2, $3, $4, $5, $6)",
        store_id,
        state.status.as_str(),
        i32::try_from(state.consecutive_failures).unwrap_or(i32::MAX),
        timestamp(state.suspended_at),
        timestamp(state.revalidation_cutoff),
        timestamp(state.last_success_at),
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Estado da loja depois de uma tentativa: falhas e suspensão (RF-37), recuperação (RF-38, RF-39) e volta
/// a ativa quando nenhuma oferta aguarda validação (RF-40). Não grava nada.
pub(crate) async fn settle_store(
    conn: &mut PgConnection,
    store_id: i64,
    current: &StoreState,
    outcome: AttemptOutcome,
    clock: i64,
) -> Result<StoreState, DbError> {
    let state = after_attempt(current, outcome, clock);
    if state.revalidation_cutoff.is_none() {
        return Ok(state);
    }
    let pending = sqlx::query_as!(
        OfferRecord,
        "SELECT id, component_id, store_id, url, catalog_position, price_cents, currency, in_stock, \
         observed_at, last_checked_at, removed_at, suspect_price_cents, suspect_since, \
         suspect_checked_at, suspect_confirmations, affiliate_url, shipping_available, \
         shipping_note, origin, source, note \
         FROM offers WHERE store_id = $1 AND removed_at IS NULL",
        store_id
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(OfferRow::try_from)
    .collect::<Result<Vec<_>, _>>()?
    .iter()
    .filter(|offer| {
        effective_status(&offer.state, &state).status == OfferStatus::PendingValidation
    })
    .count();
    Ok(after_revalidation(&state, pending))
}
