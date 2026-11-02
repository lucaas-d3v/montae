use super::enums::{Currency, OfferOrigin};
use crate::py::datetime::from_iso_format;
use crate::py::text::is_blank;

/// Valor monetário exato, em centavos inteiros. Moedas diferentes nunca são somadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money {
    pub amount_cents: u128,
    pub currency: Currency,
}

impl Money {
    pub const fn new(amount_cents: u128, currency: Currency) -> Self {
        Self {
            amount_cents,
            currency,
        }
    }

    pub fn checked_add(self, other: Self) -> Result<Self, String> {
        if self.currency != other.currency {
            return Err("cannot add money values in different currencies".to_owned());
        }
        Ok(Self::new(
            self.amount_cents + other.amount_cents,
            self.currency,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceRecord {
    pub component_id: String,
    pub store: String,
    pub price_cents: u64,
    pub last_updated_iso8601: String,
    pub source: String,
    pub currency: Currency,
    pub url: Option<String>,
    pub affiliate_url: Option<String>,
    pub in_stock: Option<bool>,
    pub shipping_available: Option<bool>,
    pub shipping_note: Option<String>,
    pub note: Option<String>,
    /// Origem do registro; `None` quando o catálogo não informa, sem presumir.
    pub origin: Option<OfferOrigin>,
    /// Instante de observação em UTC, calculado na construção. `None` significa não avaliável.
    observed_utc_micros: Option<i64>,
}

impl PriceRecord {
    pub fn new(
        component_id: impl Into<String>,
        store: impl Into<String>,
        price_cents: u64,
        currency: Currency,
        last_updated_iso8601: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        let last_updated_iso8601 = last_updated_iso8601.into();
        let observed_utc_micros = parse_utc_micros(&last_updated_iso8601);
        Self {
            component_id: component_id.into(),
            store: store.into(),
            price_cents,
            last_updated_iso8601,
            source: source.into(),
            currency,
            url: None,
            affiliate_url: None,
            in_stock: None,
            shipping_available: None,
            shipping_note: None,
            note: None,
            origin: None,
            observed_utc_micros,
        }
    }

    pub const fn observed_utc_micros(&self) -> Option<i64> {
        self.observed_utc_micros
    }

    /// Deriva de `affiliate_url`: uma URL de anúncio nunca marca o registro como afiliado.
    pub const fn affiliate(&self) -> bool {
        self.affiliate_url.is_some()
    }

    pub fn validate(&self) -> Result<(), String> {
        for (field, value) in [
            ("component_id", &self.component_id),
            ("store", &self.store),
            ("last_updated_iso8601", &self.last_updated_iso8601),
            ("source", &self.source),
        ] {
            if is_blank(value) {
                return Err(format!("price {field} must be a non-empty string"));
            }
        }
        // Um zero seria somado como preço real, e não como preço ausente.
        if self.price_cents == 0 {
            return Err("price_cents must be positive".to_owned());
        }
        if self.affiliate_url.is_some() && self.affiliate_url == self.url {
            return Err(
                "affiliate_url must be a distinct affiliate link, not the listing url".to_owned(),
            );
        }
        Ok(())
    }
}

/// Instante UTC de um texto ISO 8601 com timezone; `Z` é aceito em qualquer posição, como no
/// `value.replace("Z", "+00:00")` original.
pub fn parse_utc_micros(value: &str) -> Option<i64> {
    from_iso_format(&value.replace('Z', "+00:00"))?.utc_micros()
}
