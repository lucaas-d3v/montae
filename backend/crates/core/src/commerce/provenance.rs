//! Procedência de cada preço e o que a licença da fonte permite fazer com ele.
//!
//! Quatro coisas ficam separadas:
//!
//! 1. **Observação própria** (coleta manual, C-02): o Montaê viu o preço e guarda a série sem prazo.
//! 2. **Dado licenciado de API ou feed**: só vale enquanto a licença deixar. Com histórico proibido,
//!    só o valor atual existe, e ele vence (exibição) e expira (guarda) nos prazos da fonte.
//! 3. **Metadados** (identificador na loja, URL, vínculo com o componente): regra própria de guarda,
//!    independente do preço; o ASIN da Amazon, por exemplo, pode ficar sem prazo.
//! 4. **Preço fora do prazo**: não volta a ser exibido, exportado nem usado em histórico.

use crate::catalog::Catalog;
use crate::domain::enums::{OfferOrigin, string_enum};
use crate::domain::price::PriceRecord;

use super::policy::{CommercialPolicy, MANUAL_SOURCE};

string_enum!(
    /// Procedência de um preço, com a autorização da fonte já considerada. `Manual`: observação própria,
    /// exceção temporária de C-02. `Unknown`: origem não informada pelo registro, que aparece como tal e
    /// nunca como verificada. `Unauthorized`: fonte fora da política ou inativa, ou preço manual de loja
    /// cujo programa ativo exige fonte oficial.
    Provenance {
        Manual => "manual",
        Api => "api",
        Feed => "feed",
        Unknown => "unknown",
        Unauthorized => "unauthorized",
    }
);

/// O que pode ser guardado do preço de uma fonte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceRetention {
    /// Série completa, sem prazo (observação própria ou licença que permite histórico).
    History,
    /// Só o valor atual, sem série. `max_micros`: prazo para apagar o valor; `None`, sem prazo.
    CurrentOnly { max_micros: Option<i64> },
}

/// Fonte do preço: a declarada no registro ou, para coleta manual sem declaração, a manual.
pub fn source_of(price: &PriceRecord) -> Option<&str> {
    price
        .source_key
        .as_deref()
        .or_else(|| (price.origin == Some(OfferOrigin::Manual)).then_some(MANUAL_SOURCE))
}

pub fn classify(price: &PriceRecord, policy: &CommercialPolicy) -> Provenance {
    let Some(origin) = price.origin else {
        return Provenance::Unknown;
    };
    let Some(source) = source_of(price) else {
        return Provenance::Unauthorized;
    };
    let authorized = policy
        .active_source(source, origin)
        .is_ok_and(|rules| rules.stores.contains(&price.store));
    match origin {
        // Política vazia (testes sem comércio): a coleta manual continua valendo como hoje.
        OfferOrigin::Manual
            if (authorized || policy.sources.is_empty())
                && policy.manual_prices_allowed(&price.store) =>
        {
            Provenance::Manual
        }
        OfferOrigin::Api if authorized => Provenance::Api,
        OfferOrigin::Feed if authorized => Provenance::Feed,
        _ => Provenance::Unauthorized,
    }
}

/// Retenção do preço de uma fonte. Fonte desconhecida não guarda nada além do valor atual, que vence na
/// hora (`Some(0)`).
pub fn price_retention(policy: &CommercialPolicy, source_key: &str) -> PriceRetention {
    if policy.history_allowed(source_key) {
        PriceRetention::History
    } else {
        PriceRetention::CurrentOnly {
            max_micros: policy.price_storage_micros(source_key),
        }
    }
}

/// Se o valor guardado de um preço já passou do prazo da licença.
pub fn storage_expired(
    policy: &CommercialPolicy,
    source_key: &str,
    observed_utc_micros: i64,
    now_utc_micros: i64,
) -> bool {
    policy
        .price_storage_micros(source_key)
        .is_some_and(|max| now_utc_micros - observed_utc_micros > max)
}

/// Catálogo que pode ser servido: sem preço de procedência não autorizada, com a validade de exibição de
/// cada fonte. Devolve quantos preços saíram.
pub fn publishable(mut catalog: Catalog, policy: &CommercialPolicy) -> (Catalog, usize) {
    let removed =
        catalog.retain_prices(|price| classify(price, policy) != Provenance::Unauthorized);
    catalog.set_source_validity(policy.display_validity());
    (catalog, removed)
}
