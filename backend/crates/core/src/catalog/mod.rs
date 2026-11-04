//! Catálogo de componentes e preços em memória.

pub mod loader;
pub mod writer;

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::domain::component::Component;
use crate::domain::enums::{CatalogState, ComponentType, Currency, OfferOrigin};
use crate::domain::price::{PriceRecord, parse_utc_micros};
use crate::py::datetime::from_iso_format;

pub const MICROS_PER_DAY: i64 = 86_400_000_000;
/// Validade de um preço de coleta manual, contada da verificação. Decisão C-02 (02/11/2026): dado
/// vencido não entra em recomendação. As 6 horas de RF-02 valem para a coleta automática, que ainda
/// não existe.
pub const DEFAULT_MAX_PRICE_AGE_DAYS: u32 = 7;
/// Antecedência com que um preço prestes a vencer passa a ser sinalizado. Com a janela de 7 dias, um
/// aviso maior deixaria todo preço sempre "a vencer".
pub const PRICE_EXPIRY_WARNING_DAYS: i64 = 2;
/// Validade de um preço de API ou feed oficial, contada da última verificação aceita (RF-02): depois de 6
/// horas sem coleta bem-sucedida, ele sai das recomendações.
pub const OFFICIAL_MAX_AGE_MICROS: i64 = 6 * 3_600_000_000;
/// Aviso de vencimento para preço de fonte oficial: com a coleta de hora em hora, menos de 1 hora de
/// validade significa várias coletas perdidas.
pub const OFFICIAL_EXPIRY_WARNING_MICROS: i64 = 3_600_000_000;

/// Situação dos preços do catálogo, da pior condição encontrada para a melhor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceState {
    Current,
    Expiring,
    Stale,
    #[serde(rename = "none")]
    NoPrices,
}

/// Contagens de idade e disponibilidade de todos os registros de preço em um instante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceReport<'a> {
    pub total: usize,
    pub stale: usize,
    pub expiring_soon: usize,
    pub unavailable: usize,
    pub availability_unknown: usize,
    pub oldest_observed_at: Option<&'a str>,
}

impl PriceReport<'_> {
    pub const fn state(&self) -> PriceState {
        if self.total == 0 {
            PriceState::NoPrices
        } else if self.stale > 0 {
            PriceState::Stale
        } else if self.expiring_soon > 0 {
            PriceState::Expiring
        } else {
            PriceState::Current
        }
    }
}

/// Dados de entrada de um catálogo; `Catalog::new` os valida.
#[derive(Debug, Clone)]
pub struct CatalogParts {
    pub components: Vec<Component>,
    pub prices: Vec<PriceRecord>,
    pub format_version: Option<u32>,
    pub updated_at: Option<String>,
    pub state: CatalogState,
    pub explanation: Option<String>,
    pub max_price_age_days: u32,
}

impl Default for CatalogParts {
    fn default() -> Self {
        Self {
            components: Vec::new(),
            prices: Vec::new(),
            format_version: None,
            updated_at: None,
            state: CatalogState::Loaded,
            explanation: None,
            max_price_age_days: DEFAULT_MAX_PRICE_AGE_DAYS,
        }
    }
}

/// Seleção de preço determinística: vale o primeiro registro do componente na moeda pedida.
/// Registros em outras moedas nunca são convertidos nem somados.
#[derive(Debug)]
pub struct Catalog {
    pub components: Vec<Component>,
    pub prices: Vec<PriceRecord>,
    pub format_version: Option<u32>,
    pub updated_at: Option<String>,
    pub state: CatalogState,
    pub explanation: Option<String>,
    pub max_price_age_days: u32,
    prices_by_component: HashMap<String, Vec<usize>>,
    /// Validade de exibição por fonte oficial, da política comercial; sem entrada, vale a da origem.
    source_validity: HashMap<String, i64>,
}

impl Catalog {
    pub fn new(parts: CatalogParts) -> Result<Self, String> {
        let CatalogParts {
            components,
            prices,
            format_version,
            updated_at,
            mut state,
            explanation,
            max_price_age_days,
        } = parts;

        if format_version == Some(0) {
            return Err("catalog format_version must be positive".to_owned());
        }
        if let Some(value) = &updated_at {
            validate_aware_datetime(value, "catalog updated_at")?;
        }
        if state == CatalogState::Unavailable && !components.is_empty() {
            return Err("an unavailable catalog must not contain components".to_owned());
        }

        let mut seen = HashSet::new();
        for component in &components {
            component.validate()?;
            if !seen.insert(component.id.as_str()) {
                return Err(format!(
                    "duplicate component id in catalog: {}",
                    component.id
                ));
            }
        }

        let mut prices_by_component: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, price) in prices.iter().enumerate() {
            price.validate()?;
            if !seen.contains(price.component_id.as_str()) {
                return Err(format!(
                    "catalog price references unknown component: {}",
                    price.component_id
                ));
            }
            prices_by_component
                .entry(price.component_id.clone())
                .or_default()
                .push(index);
        }

        // Um catálogo sem estado explícito descreve o próprio conteúdo.
        if components.is_empty() && state == CatalogState::Loaded {
            state = CatalogState::Empty;
        } else if !components.is_empty() && state == CatalogState::Empty {
            state = CatalogState::Loaded;
        }

        Ok(Self {
            components,
            prices,
            format_version,
            updated_at,
            state,
            explanation,
            max_price_age_days,
            prices_by_component,
            source_validity: HashMap::new(),
        })
    }

    /// Mantém só os preços aceitos por `keep`, na mesma ordem. Devolve quantos saíram.
    pub fn retain_prices(&mut self, mut keep: impl FnMut(&PriceRecord) -> bool) -> usize {
        let before = self.prices.len();
        self.prices.retain(|price| keep(price));
        self.prices_by_component.clear();
        for (index, price) in self.prices.iter().enumerate() {
            self.prices_by_component
                .entry(price.component_id.clone())
                .or_default()
                .push(index);
        }
        before - self.prices.len()
    }

    /// Validade de exibição por fonte, em microssegundos (`CommercialPolicy::display_validity`).
    pub fn set_source_validity(&mut self, validity: HashMap<String, i64>) {
        self.source_validity = validity;
    }

    pub fn empty(explanation: Option<&str>) -> Self {
        Self::new(CatalogParts {
            state: CatalogState::Empty,
            explanation: Some(
                explanation
                    .unwrap_or("Nenhum componente foi carregado no catálogo.")
                    .to_owned(),
            ),
            ..CatalogParts::default()
        })
        .expect("um catálogo vazio é sempre válido")
    }

    pub fn unavailable(explanation: impl Into<String>) -> Self {
        Self::new(CatalogParts {
            state: CatalogState::Unavailable,
            explanation: Some(explanation.into()),
            ..CatalogParts::default()
        })
        .expect("um catálogo indisponível sem componentes é sempre válido")
    }

    pub fn components_of_type(
        &self,
        component_type: ComponentType,
    ) -> impl Iterator<Item = &Component> {
        self.components
            .iter()
            .filter(move |component| component.component_type == component_type)
    }

    pub fn component_by_id(&self, component_id: &str) -> Option<&Component> {
        self.components
            .iter()
            .find(|component| component.id == component_id)
    }

    /// Todos os registros de preço de um componente, na ordem do catálogo.
    pub fn prices_of(&self, component_id: &str) -> impl Iterator<Item = &PriceRecord> {
        self.prices_by_component
            .get(component_id)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|&index| &self.prices[index])
    }

    pub fn price_for(&self, component_id: &str, currency: Currency) -> Option<&PriceRecord> {
        self.prices_of(component_id)
            .find(|price| price.currency == currency)
    }

    /// Se o componente só tem preço fora da moeda pedida. O valor não é convertido nem entra no
    /// total, mas é exposto separadamente de um preço totalmente ausente.
    pub fn has_price_in_other_currency(&self, component_id: &str, currency: Currency) -> bool {
        self.price_for(component_id, currency).is_none()
            && self.prices_of(component_id).next().is_some()
    }

    /// Se o preço está fora da janela de freshness em relação ao instante `now_utc_micros`.
    ///
    /// A referência é o tempo atual, não o `updated_at` do catálogo: um catálogo antigo não pode
    /// fazer preços antigos parecerem atuais. Uma observação no futuro é erro de dados e não comprova
    /// nada, então também não vale como atual. Datas inválidas são não avaliáveis, não vencidas.
    pub fn is_price_stale(&self, price: &PriceRecord, now_utc_micros: i64) -> bool {
        price.observed_utc_micros().is_some_and(|observed| {
            observed > now_utc_micros
                || self.price_time_left(price, now_utc_micros).unwrap_or(0) < 0
        })
    }

    /// Validade de um preço pela origem: 6 horas para API ou feed oficial (RF-02); para coleta manual
    /// ou origem não informada, `max_price_age_days` (7 dias, C-02).
    pub fn validity_micros(&self, origin: Option<OfferOrigin>) -> i64 {
        if origin.is_some_and(OfferOrigin::is_official) {
            OFFICIAL_MAX_AGE_MICROS
        } else {
            i64::from(self.max_price_age_days) * MICROS_PER_DAY
        }
    }

    /// Validade do preço: a da fonte, quando a política comercial a define; senão, a da origem.
    pub fn validity_of(&self, price: &PriceRecord) -> i64 {
        self.source_override(price)
            .unwrap_or_else(|| self.validity_micros(price.origin))
    }

    fn source_override(&self, price: &PriceRecord) -> Option<i64> {
        price
            .source_key
            .as_deref()
            .and_then(|key| self.source_validity.get(key))
            .copied()
    }

    /// Microssegundos até o preço sair da janela; negativo depois disso. `None` se a data é inválida.
    pub fn price_time_left(&self, price: &PriceRecord, now_utc_micros: i64) -> Option<i64> {
        price
            .observed_utc_micros()
            .map(|observed| observed + self.validity_of(price) - now_utc_micros)
    }

    /// Resume idade e disponibilidade de todos os preços no instante `now_utc_micros`.
    pub fn price_report(&self, now_utc_micros: i64) -> PriceReport<'_> {
        let mut report = PriceReport {
            total: self.prices.len(),
            stale: 0,
            expiring_soon: 0,
            unavailable: 0,
            availability_unknown: 0,
            oldest_observed_at: self
                .prices
                .iter()
                .filter_map(|price| Some((price.observed_utc_micros()?, price)))
                .min_by_key(|(observed, _)| *observed)
                .map(|(_, price)| price.last_updated_iso8601.as_str()),
        };
        for price in &self.prices {
            let standard = if price.origin.is_some_and(OfferOrigin::is_official) {
                OFFICIAL_EXPIRY_WARNING_MICROS
            } else {
                PRICE_EXPIRY_WARNING_DAYS * MICROS_PER_DAY
            };
            // Validade curta da fonte (Amazon: 1 hora) pede aviso proporcional, senão tudo estaria "a vencer".
            let warning = self
                .source_override(price)
                .map_or(standard, |validity| standard.min(validity / 4));
            if self.is_price_stale(price, now_utc_micros) {
                report.stale += 1;
            } else if self
                .price_time_left(price, now_utc_micros)
                .is_some_and(|left| left <= warning)
            {
                report.expiring_soon += 1;
            }
            match price.in_stock {
                Some(true) => {}
                Some(false) => report.unavailable += 1,
                None => report.availability_unknown += 1,
            }
        }
        report
    }
}

fn validate_aware_datetime(value: &str, field: &str) -> Result<(), String> {
    if crate::py::text::is_blank(value) {
        return Err(format!("{field} must be a non-empty ISO 8601 string"));
    }
    let normalized = value.replace('Z', "+00:00");
    if from_iso_format(&normalized).is_none() {
        return Err(format!("{field} must be a valid ISO 8601 datetime"));
    }
    if parse_utc_micros(value).is_none() {
        return Err(format!("{field} must include a timezone offset"));
    }
    Ok(())
}
