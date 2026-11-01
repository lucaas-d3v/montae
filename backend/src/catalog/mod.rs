//! Catálogo de componentes e preços em memória.

pub mod loader;

use std::collections::{HashMap, HashSet};

use crate::domain::component::Component;
use crate::domain::enums::{CatalogState, ComponentType, Currency};
use crate::domain::price::{PriceRecord, parse_utc_micros};
use crate::py::datetime::from_iso_format;

const MICROS_PER_DAY: i64 = 86_400_000_000;
pub const DEFAULT_MAX_PRICE_AGE_DAYS: u32 = 30;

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
    /// fazer preços antigos parecerem atuais. Datas inválidas são não avaliáveis, não vencidas.
    pub fn is_price_stale(&self, price: &PriceRecord, now_utc_micros: i64) -> bool {
        price.observed_utc_micros().is_some_and(|observed| {
            now_utc_micros - observed > i64::from(self.max_price_age_days) * MICROS_PER_DAY
        })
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
