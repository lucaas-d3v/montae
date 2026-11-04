//! O que uma fonte oficial devolveu, validado antes de virar observação: origem, preço e moeda (RF-32,
//! RF-33, PT-05). O que falta continua desconhecido; o que é inválido é recusado com motivo, nunca
//! corrigido nem presumido.

use super::offer::{Observation, ObservationError};
use crate::domain::enums::{Currency, OfferOrigin};

/// Preço como a fonte o entregou, antes de qualquer validação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPrice {
    pub price_cents: Option<i64>,
    /// Código ISO 4217 como veio da fonte.
    pub currency: Option<String>,
    /// `None`: a fonte não informou o estoque. Continua desconhecido (RF-03, RF-33).
    pub in_stock: Option<bool>,
    /// Instante da leitura na fonte, em microssegundos UTC.
    pub observed_at: Option<i64>,
}

/// Por que um item da fonte não virou observação. O código vai para `collection_issues.reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rejection {
    /// A fonte não é API nem feed oficial.
    NotOfficial,
    MissingPrice,
    /// Zero, negativo ou grande demais para centavos.
    InvalidPrice,
    MissingCurrency,
    UnknownCurrency,
    /// Moeda diferente da oferta: nunca é convertida (PT-05).
    CurrencyMismatch,
    MissingObservedAt,
    /// Recusas do ciclo de vida da oferta.
    InFuture,
    Conflict,
}

impl Rejection {
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotOfficial => "origin_not_official",
            Self::MissingPrice => "missing_price",
            Self::InvalidPrice => "invalid_price",
            Self::MissingCurrency => "missing_currency",
            Self::UnknownCurrency => "unknown_currency",
            Self::CurrencyMismatch => "currency_mismatch",
            Self::MissingObservedAt => "missing_observed_at",
            Self::InFuture => "observed_in_future",
            Self::Conflict => "conflicting_observation",
        }
    }

    /// Recusa equivalente a um erro do ciclo de vida.
    pub const fn from_observation(error: ObservationError) -> Self {
        match error {
            ObservationError::ZeroPrice => Self::InvalidPrice,
            ObservationError::CurrencyChanged { .. } => Self::CurrencyMismatch,
            ObservationError::Conflict => Self::Conflict,
            ObservationError::InFuture => Self::InFuture,
        }
    }
}

/// Valida o item de uma fonte de origem `origin` para uma oferta na moeda `offer_currency`.
pub fn validate(
    origin: OfferOrigin,
    raw: &RawPrice,
    offer_currency: Currency,
) -> Result<Observation, Rejection> {
    if !origin.is_official() {
        return Err(Rejection::NotOfficial);
    }
    let cents = raw.price_cents.ok_or(Rejection::MissingPrice)?;
    let price_cents = u64::try_from(cents)
        .ok()
        .filter(|&cents| cents > 0 && i64::try_from(cents).is_ok())
        .ok_or(Rejection::InvalidPrice)?;
    let text = raw
        .currency
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or(Rejection::MissingCurrency)?;
    let currency = Currency::parse(text).ok_or(Rejection::UnknownCurrency)?;
    if currency != offer_currency {
        return Err(Rejection::CurrencyMismatch);
    }
    Ok(Observation {
        price_cents,
        currency,
        in_stock: raw.in_stock,
        observed_at: raw.observed_at.ok_or(Rejection::MissingObservedAt)?,
    })
}
