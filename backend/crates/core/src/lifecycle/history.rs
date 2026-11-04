//! Séries do gráfico público de preços (RF-20, RF-23 a RF-30; P-03, P-04), a partir do que o histórico
//! guarda: o primeiro e o último preço de cada dia em que o preço mudou ou a linha recomeçou
//! (`price_points`) e os eventos que interrompem ou retomam a linha (`offer_events`).
//!
//! - Uma série por oferta, só na moeda pedida: moedas nunca se misturam.
//! - `price_cents: null` interrompe a linha: oferta esgotada (RF-29) ou fora do catálogo (RF-22). Ela
//!   recomeça no preço de retorno (RF-30). Preço suspeito nunca entra (P-03).
//! - Cada linha termina onde o dado termina: agora, se a oferta está ativa e dentro da validade; senão, na
//!   última verificação aceita. Nada é estendido além do que foi verificado.
//! - `lowest` é o menor preço entre as ofertas com linha em cada instante, o que o gráfico mostra (P-03).
//!   O menor e o maior preço do período saem dela (RF-20, RF-24).
//! - No período, a linha começa no preço em vigor no início da janela, se havia dado verificado nela.

use super::offer::{OfferEventKind, OfferStatus};
use crate::catalog::{MICROS_PER_DAY, OFFICIAL_MAX_AGE_MICROS};
use crate::domain::enums::OfferOrigin;

/// Períodos do gráfico (RF-26); o padrão é 30 dias (RF-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    Last7Days,
    Last30Days,
    Last90Days,
    All,
}

impl Period {
    pub const DEFAULT: Self = Self::Last30Days;
    pub const ALL: &'static [Self] = &[
        Self::Last7Days,
        Self::Last30Days,
        Self::Last90Days,
        Self::All,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Last7Days => "7d",
            Self::Last30Days => "30d",
            Self::Last90Days => "90d",
            Self::All => "all",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|period| period.as_str() == value)
    }

    /// Duração da janela; `None` para todo o histórico.
    pub const fn days(self) -> Option<i64> {
        match self {
            Self::Last7Days => Some(7),
            Self::Last30Days => Some(30),
            Self::Last90Days => Some(90),
            Self::All => None,
        }
    }
}

/// Uma linha de `price_points`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayPoint {
    pub first_price_cents: u64,
    pub first_at: i64,
    pub last_price_cents: u64,
    pub last_at: i64,
}

/// Um evento de `offer_events`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryEvent {
    pub kind: OfferEventKind,
    pub price_cents: Option<u64>,
    pub at: i64,
}

/// Histórico gravado de uma oferta e o estado atual que delimita o fim da linha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferHistory {
    pub points: Vec<DayPoint>,
    pub events: Vec<HistoryEvent>,
    pub status: OfferStatus,
    pub verified_at: i64,
    pub price_cents: u64,
    pub in_stock: Option<bool>,
    /// Origem do dado aceito: API ou feed oficial valem 6 horas (RF-02); o resto, a validade manual.
    pub origin: Option<OfferOrigin>,
}

/// Ponto de uma série; `price_cents: None` interrompe a linha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesPoint {
    pub at: i64,
    pub price_cents: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extreme {
    pub price_cents: u64,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentHistory {
    /// Início da janela; `None` em todo o histórico.
    pub from: Option<i64>,
    pub to: i64,
    /// Uma série por oferta, na ordem recebida.
    pub offers: Vec<Vec<SeriesPoint>>,
    pub lowest: Vec<SeriesPoint>,
    pub lowest_price: Option<Extreme>,
    pub highest_price: Option<Extreme>,
}

/// Linha completa de uma oferta, sem janela.
fn offer_line(offer: &OfferHistory, now: i64, max_age_micros: i64) -> Vec<SeriesPoint> {
    // (instante, ordem no instante, preço): no mesmo instante, o preço vem antes da interrupção.
    let mut entries: Vec<(i64, u8, Option<u64>)> = Vec::new();
    for point in &offer.points {
        entries.push((point.first_at, 0, Some(point.first_price_cents)));
        if (point.last_at, point.last_price_cents) != (point.first_at, point.first_price_cents) {
            entries.push((point.last_at, 0, Some(point.last_price_cents)));
        }
    }
    for event in &offer.events {
        match event.kind {
            OfferEventKind::BecameUnavailable | OfferEventKind::Removed => {
                entries.push((event.at, 1, None));
            }
            OfferEventKind::BecameAvailable | OfferEventKind::AvailabilityUnknown => {
                if let Some(price) = event.price_cents {
                    entries.push((event.at, 0, Some(price)));
                }
            }
            // A volta ao catálogo e a confirmação de preço já gravam o ponto; a suspeita nunca entra.
            OfferEventKind::PriceChanged
            | OfferEventKind::Suspected
            | OfferEventKind::Reactivated
            | OfferEventKind::Restored => {}
        }
    }
    entries.sort_by_key(|&(at, order, _)| (at, order));

    // Sem repetição: um ponto só quando a linha muda; uma interrupção antes do primeiro preço não desenha
    // nada.
    let mut line: Vec<SeriesPoint> = Vec::new();
    for (at, _, price_cents) in entries {
        let previous = line.last().map(|point| point.price_cents);
        if previous == Some(price_cents) || (line.is_empty() && price_cents.is_none()) {
            continue;
        }
        line.push(SeriesPoint { at, price_cents });
    }

    // Fim da linha: agora, se o dado continua válido; senão, a última verificação aceita.
    if let Some(&SeriesPoint {
        at: last_at,
        price_cents: Some(price),
    }) = line.last()
    {
        let validity = if offer.origin.is_some_and(OfferOrigin::is_official) {
            OFFICIAL_MAX_AGE_MICROS
        } else {
            max_age_micros
        };
        let current = offer.status == OfferStatus::Active
            && offer.in_stock != Some(false)
            && now - offer.verified_at <= validity;
        let end = if current { now } else { offer.verified_at };
        if offer.status != OfferStatus::Removed && end > last_at {
            line.push(SeriesPoint {
                at: end,
                price_cents: Some(price),
            });
        }
    }
    line
}

/// Recorta a linha na janela `[from, to]`, começando pelo preço em vigor em `from`.
fn window(line: &[SeriesPoint], from: Option<i64>, to: i64) -> Vec<SeriesPoint> {
    let Some(from) = from else {
        return line
            .iter()
            .copied()
            .filter(|point| point.at <= to)
            .collect();
    };
    let mut out = Vec::new();
    let carried = line.iter().rev().find(|point| point.at <= from);
    let continues = line.iter().any(|point| point.at > from);
    if let Some(&SeriesPoint {
        price_cents: Some(price),
        ..
    }) = carried
        && continues
    {
        out.push(SeriesPoint {
            at: from,
            price_cents: Some(price),
        });
    }
    out.extend(
        line.iter()
            .copied()
            .filter(|point| point.at > from && point.at <= to),
    );
    out
}

/// Menor preço entre as séries em cada instante em que alguma delas muda.
fn lowest_line(series: &[Vec<SeriesPoint>], to: i64) -> Vec<SeriesPoint> {
    // (instante, fase, série, valor). Fase 0 aplica os pontos; fase 1 encerra a série que termina antes
    // de `to`, porque depois do último ponto ela não tem mais dado.
    let mut changes: Vec<(i64, u8, usize, Option<u64>)> = Vec::new();
    for (index, line) in series.iter().enumerate() {
        for point in line {
            changes.push((point.at, 0, index, point.price_cents));
        }
        if let Some(last) = line.last()
            && last.at < to
            && last.price_cents.is_some()
        {
            changes.push((last.at, 1, index, None));
        }
    }
    changes.sort_by_key(|&(at, phase, index, _)| (at, phase, index));

    let mut values: Vec<Option<u64>> = vec![None; series.len()];
    let mut out: Vec<SeriesPoint> = Vec::new();
    let mut position = 0;
    let mut last_at = None;
    while position < changes.len() {
        let (at, phase, _, _) = changes[position];
        while position < changes.len() && (changes[position].0, changes[position].1) == (at, phase)
        {
            values[changes[position].2] = changes[position].3;
            position += 1;
        }
        last_at = Some(at);
        let lowest = values.iter().flatten().min().copied();
        let previous = out.last().map(|point| point.price_cents);
        if previous != Some(lowest) && !(out.is_empty() && lowest.is_none()) {
            out.push(SeriesPoint {
                at,
                price_cents: lowest,
            });
        }
    }
    // Como em cada oferta, a linha vai até onde ainda há dado, não só até a última mudança.
    if let (Some(at), Some(last)) = (last_at, out.last().copied())
        && last.price_cents.is_some()
        && at > last.at
    {
        out.push(SeriesPoint {
            at,
            price_cents: last.price_cents,
        });
    }
    out
}

fn extreme(line: &[SeriesPoint], better: impl Fn(u64, u64) -> bool) -> Option<Extreme> {
    let mut found: Option<Extreme> = None;
    for point in line {
        if let Some(price) = point.price_cents
            && found.is_none_or(|current| better(price, current.price_cents))
        {
            found = Some(Extreme {
                price_cents: price,
                at: point.at,
            });
        }
    }
    found
}

/// Séries do gráfico de um componente no período, com `now` como relógio. `max_age_micros` é a validade
/// do preço de coleta manual (a mesma do motor); preço de fonte oficial vale 6 horas. A linha não segue
/// além do dado válido.
pub fn build(
    offers: &[OfferHistory],
    period: Period,
    now: i64,
    max_age_micros: i64,
) -> ComponentHistory {
    let from = period.days().map(|days| now - days * MICROS_PER_DAY);
    let series: Vec<Vec<SeriesPoint>> = offers
        .iter()
        .map(|offer| window(&offer_line(offer, now, max_age_micros), from, now))
        .collect();
    let lowest = lowest_line(&series, now);
    ComponentHistory {
        from,
        to: now,
        lowest_price: extreme(&lowest, |price, best| price < best),
        highest_price: extreme(&lowest, |price, best| price > best),
        offers: series,
        lowest,
    }
}
