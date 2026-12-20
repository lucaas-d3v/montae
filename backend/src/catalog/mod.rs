//! Catálogo de componentes e preços em memória.

pub mod loader;

use std::collections::{HashMap, HashSet};

use crate::domain::component::Component;
use crate::domain::enums::{CatalogState, ComponentType, Currency, PriceFreshness};
use crate::domain::price::{PriceRecord, dedupe_price_ids, parse_utc_micros};
use crate::py::datetime::from_iso_format;

const MICROS_PER_DAY: i64 = 86_400_000_000;
/// Até esta idade, em dias, o preço é `fresh`.
pub const DEFAULT_FRESH_PRICE_DAYS: u32 = 30;
/// Acima desta idade, em dias, o preço é `stale` e a montagem não é recomendada. Entre as duas
/// janelas o preço é `aging`: recomendável, com aviso para conferir na loja.
pub const DEFAULT_MAX_PRICE_AGE_DAYS: u32 = 90;

/// Dados de entrada de um catálogo; `Catalog::new` os valida.
#[derive(Debug, Clone)]
pub struct CatalogParts {
    pub components: Vec<Component>,
    pub prices: Vec<PriceRecord>,
    pub format_version: Option<u32>,
    pub updated_at: Option<String>,
    pub state: CatalogState,
    pub explanation: Option<String>,
    pub fresh_price_days: u32,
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
            fresh_price_days: DEFAULT_FRESH_PRICE_DAYS,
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
    pub fresh_price_days: u32,
    pub max_price_age_days: u32,
    prices_by_component: HashMap<String, Vec<usize>>,
}

impl Catalog {
    pub fn new(parts: CatalogParts) -> Result<Self, String> {
        let CatalogParts {
            components,
            mut prices,
            format_version,
            updated_at,
            mut state,
            explanation,
            fresh_price_days,
            max_price_age_days,
        } = parts;

        validate_price_windows(fresh_price_days, max_price_age_days)?;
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

        // O loader já rejeita ids repetidos no formato 2; aqui só os ids derivados podem colidir.
        dedupe_price_ids(&mut prices);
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
            fresh_price_days,
            max_price_age_days,
            prices_by_component,
        })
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

    /// Registro de preço pelo id estável usado em `/r/{price_id}`.
    pub fn price_by_id(&self, price_id: &str) -> Option<&PriceRecord> {
        self.prices.iter().find(|price| price.id == price_id)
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

    /// Substitui as janelas de frescor, por exemplo com os valores do ambiente.
    pub fn with_price_windows(
        mut self,
        fresh_price_days: u32,
        max_price_age_days: u32,
    ) -> Result<Self, String> {
        validate_price_windows(fresh_price_days, max_price_age_days)?;
        self.fresh_price_days = fresh_price_days;
        self.max_price_age_days = max_price_age_days;
        Ok(self)
    }

    /// Estado de frescor do preço em relação ao instante `now_utc_micros`: `Fresh` até
    /// `fresh_price_days` inclusive, `Aging` até `max_price_age_days` inclusive e `Stale` depois.
    ///
    /// A referência é o tempo atual, não o `updated_at` do catálogo: um catálogo antigo não pode
    /// fazer preços antigos parecerem atuais. Datas inválidas são não avaliáveis (`None`), nunca
    /// vencidas nem atuais.
    pub fn price_freshness(
        &self,
        price: &PriceRecord,
        now_utc_micros: i64,
    ) -> Option<PriceFreshness> {
        let age = now_utc_micros.saturating_sub(price.observed_utc_micros()?);
        let days = |window: u32| i64::from(window) * MICROS_PER_DAY;
        Some(if age > days(self.max_price_age_days) {
            PriceFreshness::Stale
        } else if age > days(self.fresh_price_days) {
            PriceFreshness::Aging
        } else {
            PriceFreshness::Fresh
        })
    }

    /// Se o preço passou de `max_price_age_days` e não pode mais ser recomendado.
    pub fn is_price_stale(&self, price: &PriceRecord, now_utc_micros: i64) -> bool {
        self.price_freshness(price, now_utc_micros) == Some(PriceFreshness::Stale)
    }
}

fn validate_price_windows(fresh_price_days: u32, max_price_age_days: u32) -> Result<(), String> {
    if fresh_price_days > max_price_age_days {
        return Err(format!(
            "fresh_price_days ({fresh_price_days}) must not exceed max_price_age_days \
             ({max_price_age_days})"
        ));
    }
    Ok(())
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
