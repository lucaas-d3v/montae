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
    /// Fonte de dados da política comercial que produziu o registro. Vem do banco; no arquivo, a coleta
    /// manual fica implícita.
    pub source_key: Option<String>,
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
            source_key: None,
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

/// Instante UTC no formato do catálogo: `2026-11-01T13:45:17Z`, com microssegundos só quando houver. É o
/// inverso de [`parse_utc_micros`] para qualquer instante representável.
pub fn format_utc_micros(micros: i64) -> String {
    let seconds = micros.div_euclid(1_000_000);
    let fraction = micros.rem_euclid(1_000_000);
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let second_of_day = seconds.rem_euclid(86_400);
    let base = format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        second_of_day / 3_600,
        second_of_day % 3_600 / 60,
        second_of_day % 60
    );
    if fraction == 0 {
        format!("{base}Z")
    } else {
        format!("{base}.{fraction:06}Z")
    }
}

/// Data do calendário gregoriano a partir dos dias desde 1970-01-01 (algoritmo de Howard Hinnant).
const fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}
