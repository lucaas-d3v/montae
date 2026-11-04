//! Ciclo de vida de uma oferta: o que cada observação faz com o estado gravado, com o histórico e com a
//! publicação (RF-02, RF-03, RF-16 a RF-19, RF-22, RF-27 a RF-30, RF-39; P-01, P-03, P-04).
//!
//! **Situação efetiva** ([`effective_status`]), pela precedência de `ARCHITECTURE.md`, seção 5; a
//! primeira regra que se aplica vence:
//!
//! | # | Condição | Situação | Publicada e recomendável? |
//! | --- | --- | --- | --- |
//! | 1 | Oferta saiu do catálogo | `removed` | Não; só o histórico (RF-22) |
//! | 2 | Loja suspensa (3 falhas) | `suspended` (`store_suspended`) | Não (RF-81) |
//! | 3 | Preço suspeito sem confirmação | `suspended` (`suspect_price`) | Não (RF-17, RF-18) |
//! | 4 | Loja voltou e a oferta não foi verificada depois da suspensão | `pending_validation` | Não (RF-39, RF-40) |
//! | 5 | Nenhuma das anteriores | `active` | Sim, se o preço estiver na validade (RF-02) e o estoque confirmado |
//!
//! Validade pelo tempo e estoque não são situações: o motor os avalia na busca. Uma oferta `active` com
//! preço vencido aparece como desatualizada, e uma esgotada como indisponível, como antes.
//!
//! **Preço suspeito (provisório, C-05 pendente):** queda de 50% ou mais, ou alta de 100% ou mais, em
//! relação ao último preço aceito da mesma oferta. A observação suspeita não é aceita: preço, estoque e
//! data da verificação continuam os anteriores, e a oferta sai das recomendações. Ela volta quando uma
//! nova verificação trouxer preço normal, ou quando o mesmo preço for confirmado em
//! [`SUSPECT_CONFIRMATIONS`] verificações com pelo menos 1 hora entre elas (RF-18, RF-19).

use serde::Serialize;

use super::MICROS_PER_HOUR;
use super::store::{StoreState, StoreStatus};
use crate::domain::enums::{Currency, string_enum};

/// Queda, em relação ao último preço aceito, a partir da qual um preço novo é suspeito. Provisório (C-05).
pub const SUSPECT_DROP_PERCENT: u64 = 50;
/// Alta, em relação ao último preço aceito, a partir da qual um preço novo é suspeito. Provisório (C-05).
pub const SUSPECT_RISE_PERCENT: u64 = 100;
/// Verificações do mesmo preço suspeito, contando a primeira, para ele virar o novo normal. Provisório
/// (C-05).
pub const SUSPECT_CONFIRMATIONS: u32 = 3;
/// Intervalo mínimo entre duas verificações que contam como confirmação do preço suspeito (RF-18).
pub const SUSPECT_RECHECK_MICROS: i64 = MICROS_PER_HOUR;
/// Folga de relógio aceita para uma observação; além dela, a data está no futuro e é erro de dados.
pub const CLOCK_SKEW_MICROS: i64 = 5 * 60 * 1_000_000;

/// Limiar de preço suspeito e saída da suspeita. **Provisório:** C-05 espera a decisão do proprietário.
/// Os valores de [`SuspectPolicy::PROVISIONAL`] podem ser trocados por configuração (o worker lê
/// `MONTAE_SUSPECT_*`), sem mudar código e sem que isso vire decisão de produto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuspectPolicy {
    /// Queda, em %, a partir da qual o preço é suspeito.
    pub drop_percent: u64,
    /// Alta, em %, a partir da qual o preço é suspeito.
    pub rise_percent: u64,
    /// Verificações do mesmo preço, contando a primeira, para ele virar o novo normal.
    pub confirmations: u32,
    /// Intervalo mínimo entre duas verificações que contam como confirmação (RF-18).
    pub recheck_micros: i64,
}

impl SuspectPolicy {
    pub const PROVISIONAL: Self = Self {
        drop_percent: SUSPECT_DROP_PERCENT,
        rise_percent: SUSPECT_RISE_PERCENT,
        confirmations: SUSPECT_CONFIRMATIONS,
        recheck_micros: SUSPECT_RECHECK_MICROS,
    };

    /// Recusa limiares que desligariam a proteção: queda de 0% ou 100%, alta zero, confirmação única ou
    /// intervalo negativo.
    pub fn validated(self) -> Result<Self, String> {
        if !(1..=99).contains(&self.drop_percent) {
            return Err(format!(
                "queda suspeita deve ser de 1% a 99%: {}",
                self.drop_percent
            ));
        }
        if self.rise_percent == 0 {
            return Err("alta suspeita deve ser maior que 0%".to_owned());
        }
        if self.confirmations < 2 {
            return Err("um preço suspeito precisa de ao menos 2 verificações".to_owned());
        }
        if self.recheck_micros < 0 {
            return Err("o intervalo entre confirmações não pode ser negativo".to_owned());
        }
        Ok(self)
    }

    /// Se `price_cents` é suspeito em relação a `reference_cents`, o último preço aceito.
    pub fn is_suspect(self, reference_cents: u64, price_cents: u64) -> bool {
        let price = u128::from(price_cents) * 100;
        let reference = u128::from(reference_cents);
        price <= reference * u128::from(100 - self.drop_percent.min(100))
            || price >= reference * u128::from(100 + self.rise_percent)
    }
}

/// Se `price_cents` é suspeito em relação a `reference_cents`, pelo limiar provisório de C-05.
pub fn is_suspect(reference_cents: u64, price_cents: u64) -> bool {
    SuspectPolicy::PROVISIONAL.is_suspect(reference_cents, price_cents)
}

/// Uma verificação bem-sucedida da página ou do feed da oferta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observation {
    pub price_cents: u64,
    pub currency: Currency,
    /// `None`: a fonte não informou o estoque. Continua desconhecido (RF-03, RF-33).
    pub in_stock: Option<bool>,
    pub observed_at: i64,
}

/// Preço suspeito à espera de confirmação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuspectPrice {
    pub price_cents: u64,
    /// Primeira verificação que trouxe este preço.
    pub since: i64,
    /// Última verificação que contou como confirmação.
    pub checked_at: i64,
    /// Verificações que trouxeram este preço com o intervalo de [`SUSPECT_RECHECK_MICROS`], contando a
    /// primeira.
    pub confirmations: u32,
}

/// Estado gravado de uma oferta. `price_cents`, `in_stock` e `verified_at` são sempre os da última
/// observação **aceita**; uma observação suspeita fica em `suspect`, sem substituí-los.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfferState {
    pub price_cents: u64,
    pub currency: Currency,
    pub in_stock: Option<bool>,
    /// Última verificação aceita: a data mostrada como "última verificação" e a base da validade (RF-02,
    /// RF-08). No banco, `offers.observed_at`.
    pub verified_at: i64,
    /// Última observação aplicada, aceita ou não. Uma observação igual ou mais antiga não muda nada; isso
    /// torna toda gravação idempotente. No banco, `offers.last_checked_at`.
    pub checked_at: i64,
    pub removed_at: Option<i64>,
    pub suspect: Option<SuspectPrice>,
}

string_enum!(
    /// Tipos de `offer_events`. Os de disponibilidade e remoção desenham as interrupções do gráfico.
    OfferEventKind {
        PriceChanged => "price_changed",
        BecameUnavailable => "became_unavailable",
        BecameAvailable => "became_available",
        AvailabilityUnknown => "availability_unknown",
        Suspected => "suspected",
        Reactivated => "reactivated",
        Removed => "removed",
        Restored => "restored",
    }
);

/// Evento do histórico, só acrescentado (RF-21, PT-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfferEvent {
    pub kind: OfferEventKind,
    /// Preço associado: o novo preço, o preço suspeito ou o preço com que a linha volta. Indisponibilidade
    /// e remoção nunca têm preço (P-04).
    pub price_cents: Option<u64>,
    pub at: i64,
}

/// Ponto do gráfico a gravar no dia civil de `America/Sao_Paulo` do instante (P-04): o primeiro do dia
/// fixa o início; os seguintes substituem o fim (RF-27, RF-28).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PricePoint {
    pub price_cents: u64,
    pub at: i64,
}

/// O que a observação fez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObservationKind {
    /// Primeira observação da oferta.
    New,
    /// Aceita; preço e estoque iguais, só a verificação avançou.
    Unchanged,
    /// Aceita, com mudança de preço ou de estoque, ou a oferta voltou ao catálogo.
    Changed,
    /// Preço suspeito: a observação não foi aceita e a oferta está suspensa (RF-17, RF-18).
    Suspected,
    /// A suspeita acabou: o preço normalizou ou foi confirmado, e a oferta voltou (RF-19).
    Resolved,
    /// A mesma observação já tinha sido aplicada.
    Repeated,
    /// Mais antiga que a última observação aplicada: ignorada.
    Older,
}

/// Novo estado e o que gravar no histórico, na mesma transação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservationOutcome {
    pub kind: ObservationKind,
    pub state: OfferState,
    pub events: Vec<OfferEvent>,
    pub price_point: Option<PricePoint>,
}

/// Observação que não pode ser aplicada. Nada é gravado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationError {
    /// Preço zero não é preço: seria somado como valor real (PT-05).
    ZeroPrice,
    /// A moeda de uma oferta não muda; o histórico nunca mistura moedas.
    CurrencyChanged { from: Currency, to: Currency },
    /// Mesmo instante da última observação, com outro preço ou estoque: duas verdades para a mesma
    /// verificação. Uma correção exige nova verificação, com data nova (RF-42).
    Conflict,
    /// Data além do relógio atual (mais a folga): aceitá-la bloquearia as verificações seguintes.
    InFuture,
}

impl std::fmt::Display for ObservationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroPrice => formatter.write_str("preço zero não é preço"),
            Self::CurrencyChanged { from, to } => write!(
                formatter,
                "a moeda da oferta não muda ({} → {}); cadastre outra oferta",
                from.as_str(),
                to.as_str()
            ),
            Self::Conflict => formatter.write_str(
                "a verificação já registrada nesse instante tem outro preço ou estoque; registre uma \
                 nova verificação, com a data dela",
            ),
            Self::InFuture => formatter.write_str("a data da verificação está no futuro"),
        }
    }
}

fn unchanged(state: &OfferState, kind: ObservationKind) -> ObservationOutcome {
    ObservationOutcome {
        kind,
        state: *state,
        events: Vec::new(),
        price_point: None,
    }
}

/// Aplica uma observação feita em `observation.observed_at`, com `now` como relógio e o limiar
/// provisório de preço suspeito.
pub fn observe(
    current: Option<&OfferState>,
    observation: &Observation,
    now: i64,
) -> Result<ObservationOutcome, ObservationError> {
    observe_with(&SuspectPolicy::PROVISIONAL, current, observation, now)
}

/// Como [`observe`], com o limiar de preço suspeito dado.
pub fn observe_with(
    policy: &SuspectPolicy,
    current: Option<&OfferState>,
    observation: &Observation,
    now: i64,
) -> Result<ObservationOutcome, ObservationError> {
    if observation.price_cents == 0 {
        return Err(ObservationError::ZeroPrice);
    }
    if observation.observed_at > now.saturating_add(CLOCK_SKEW_MICROS) {
        return Err(ObservationError::InFuture);
    }
    let at = observation.observed_at;
    let Some(current) = current else {
        // Primeira observação: o gráfico começa aqui, se a oferta não estiver esgotada (RF-29).
        return Ok(ObservationOutcome {
            kind: ObservationKind::New,
            state: OfferState {
                price_cents: observation.price_cents,
                currency: observation.currency,
                in_stock: observation.in_stock,
                verified_at: at,
                checked_at: at,
                removed_at: None,
                suspect: None,
            },
            events: Vec::new(),
            price_point: (observation.in_stock != Some(false)).then_some(PricePoint {
                price_cents: observation.price_cents,
                at,
            }),
        });
    };
    if current.currency != observation.currency {
        return Err(ObservationError::CurrencyChanged {
            from: current.currency,
            to: observation.currency,
        });
    }
    if at < current.checked_at {
        return Ok(unchanged(current, ObservationKind::Older));
    }
    if at == current.checked_at {
        let same = match current.suspect {
            Some(suspect) if suspect.checked_at == at => {
                suspect.price_cents == observation.price_cents
            }
            _ => {
                current.price_cents == observation.price_cents
                    && current.in_stock == observation.in_stock
            }
        };
        return if same {
            Ok(unchanged(current, ObservationKind::Repeated))
        } else {
            Err(ObservationError::Conflict)
        };
    }

    // Uma oferta fora do catálogo volta com a observação nova. A volta é registrada depois da saída: no
    // instante da observação, se ela for posterior, ou agora, quando a observação é anterior à saída.
    let restored_at = current
        .removed_at
        .map(|removed| if at > removed { at } else { now });
    let mut events = Vec::new();
    if let Some(when) = restored_at {
        events.push(OfferEvent {
            kind: OfferEventKind::Restored,
            price_cents: None,
            at: when,
        });
    }
    let mut state = OfferState {
        checked_at: at,
        removed_at: None,
        ..*current
    };

    if policy.is_suspect(current.price_cents, observation.price_cents) {
        match current.suspect {
            Some(suspect) if suspect.price_cents == observation.price_cents => {
                if at - suspect.checked_at >= policy.recheck_micros {
                    let confirmations = suspect.confirmations + 1;
                    if confirmations >= policy.confirmations {
                        // Confirmado em horas diferentes: vira o novo normal (C-05, provisório).
                        return Ok(accept(current, observation, state, events, restored_at));
                    }
                    state.suspect = Some(SuspectPrice {
                        checked_at: at,
                        confirmations,
                        ..suspect
                    });
                }
                // Antes de 1 hora a verificação não conta como confirmação (RF-18).
            }
            _ => {
                state.suspect = Some(SuspectPrice {
                    price_cents: observation.price_cents,
                    since: at,
                    checked_at: at,
                    confirmations: 1,
                });
                events.push(OfferEvent {
                    kind: OfferEventKind::Suspected,
                    price_cents: Some(observation.price_cents),
                    at,
                });
            }
        }
        // O preço suspeito não entra na linha do gráfico (P-03).
        return Ok(ObservationOutcome {
            kind: ObservationKind::Suspected,
            state,
            events,
            price_point: None,
        });
    }
    Ok(accept(current, observation, state, events, restored_at))
}

/// Aceita a observação: ela passa a ser o preço, o estoque e a verificação da oferta. `restored_at` é o
/// instante da volta ao catálogo, quando a oferta estava fora: a linha recomeça nele.
fn accept(
    current: &OfferState,
    observation: &Observation,
    mut state: OfferState,
    mut events: Vec<OfferEvent>,
    restored_at: Option<i64>,
) -> ObservationOutcome {
    let at = observation.observed_at;
    let price = observation.price_cents;
    let restored = restored_at.is_some();
    let resolved = current.suspect.is_some();
    let price_changed = price != current.price_cents;
    let stock_changed = observation.in_stock != current.in_stock;
    if resolved {
        events.push(OfferEvent {
            kind: OfferEventKind::Reactivated,
            price_cents: Some(price),
            at,
        });
    }
    if price_changed {
        events.push(OfferEvent {
            kind: OfferEventKind::PriceChanged,
            price_cents: Some(price),
            at,
        });
    }
    // Na volta ao catálogo a linha recomeça pelo ponto de preço; o estoque anterior à remoção não conta.
    if stock_changed && !restored {
        events.push(match observation.in_stock {
            Some(false) => OfferEvent {
                kind: OfferEventKind::BecameUnavailable,
                price_cents: None,
                at,
            },
            Some(true) => OfferEvent {
                kind: OfferEventKind::BecameAvailable,
                price_cents: Some(price),
                at,
            },
            None => OfferEvent {
                kind: OfferEventKind::AvailabilityUnknown,
                price_cents: Some(price),
                at,
            },
        });
    }
    // A linha está ligada enquanto a oferta não estiver confirmadamente esgotada nem fora do catálogo.
    // Ponto novo só quando o preço muda ou quando a linha recomeça (RF-27, RF-29, RF-30).
    let line_was_on = !restored && current.in_stock != Some(false);
    let line_is_on = observation.in_stock != Some(false);
    let price_point = (line_is_on && (!line_was_on || price_changed)).then_some(PricePoint {
        price_cents: price,
        at: restored_at.unwrap_or(at),
    });

    state.price_cents = price;
    state.in_stock = observation.in_stock;
    state.verified_at = at;
    state.suspect = None;
    ObservationOutcome {
        kind: if resolved {
            ObservationKind::Resolved
        } else if restored || price_changed || stock_changed {
            ObservationKind::Changed
        } else {
            ObservationKind::Unchanged
        },
        state,
        events,
        price_point,
    }
}

/// Retira a oferta do catálogo em `at` (RF-22, RF-42): ela deixa de ser publicada e seu histórico fica.
/// `None` se ela já estava fora.
pub fn withdraw(current: &OfferState, at: i64) -> Option<ObservationOutcome> {
    current.removed_at.is_none().then(|| ObservationOutcome {
        kind: ObservationKind::Changed,
        state: OfferState {
            removed_at: Some(at),
            ..*current
        },
        events: vec![OfferEvent {
            kind: OfferEventKind::Removed,
            price_cents: None,
            at,
        }],
        price_point: None,
    })
}

/// Devolve ao catálogo, em `at`, uma oferta que estava fora, sem verificação nova: o dado aceito continua
/// o mesmo, com a data da verificação dele. A linha do gráfico recomeça em `at` com o preço aceito, se a
/// oferta não estiver esgotada (RF-30). `None` se ela já estava no catálogo.
pub fn restore(current: &OfferState, at: i64) -> Option<ObservationOutcome> {
    current.removed_at.map(|_| ObservationOutcome {
        kind: ObservationKind::Changed,
        state: OfferState {
            removed_at: None,
            ..*current
        },
        events: vec![OfferEvent {
            kind: OfferEventKind::Restored,
            price_cents: None,
            at,
        }],
        price_point: (current.in_stock != Some(false)).then_some(PricePoint {
            price_cents: current.price_cents,
            at,
        }),
    })
}

string_enum!(
    /// Situação efetiva de uma oferta.
    OfferStatus {
        Active => "active",
        PendingValidation => "pending_validation",
        Suspended => "suspended",
        Removed => "removed",
    }
);

string_enum!(
    /// Por que a oferta não está `active`.
    StatusReason {
        StoreSuspended => "store_suspended",
        SuspectPrice => "suspect_price",
        StoreRecovering => "store_recovering",
        Withdrawn => "withdrawn",
    }
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveStatus {
    pub status: OfferStatus,
    pub reason: Option<StatusReason>,
}

impl EffectiveStatus {
    /// Só uma oferta `active` é publicada no catálogo e chega ao motor.
    pub fn is_published(self) -> bool {
        self.status == OfferStatus::Active
    }
}

/// Situação efetiva da oferta na loja dada, pela tabela de precedência do módulo.
pub fn effective_status(offer: &OfferState, store: &StoreState) -> EffectiveStatus {
    let (status, reason) = if offer.removed_at.is_some() {
        (OfferStatus::Removed, Some(StatusReason::Withdrawn))
    } else if store.status == StoreStatus::Suspended {
        (OfferStatus::Suspended, Some(StatusReason::StoreSuspended))
    } else if offer.suspect.is_some() {
        (OfferStatus::Suspended, Some(StatusReason::SuspectPrice))
    } else if store
        .revalidation_cutoff
        .is_some_and(|cutoff| offer.verified_at <= cutoff)
    {
        (
            OfferStatus::PendingValidation,
            Some(StatusReason::StoreRecovering),
        )
    } else {
        (OfferStatus::Active, None)
    };
    EffectiveStatus { status, reason }
}
