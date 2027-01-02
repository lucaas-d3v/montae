//! Catálogo de componentes e preços em memória.

pub mod loader;

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::domain::component::Component;
use crate::domain::enums::{CatalogState, ComponentType, Currency, PriceFreshness};
use crate::domain::kit::Kit;
use crate::domain::mount::Buying;
use crate::domain::price::{PriceRecord, dedupe_price_ids, parse_utc_micros};
use crate::py::datetime::from_iso_format;

pub const MICROS_PER_DAY: i64 = 86_400_000_000;
/// Até esta idade, em dias, o preço é `fresh` (recente, sem aviso).
pub const DEFAULT_FRESH_PRICE_DAYS: u32 = 7;
/// Validade máxima de um preço de coleta manual, em dias, contada da verificação. Acima disso o
/// preço é `stale` e não entra em recomendação. Entre `fresh_price_days` e `max_price_age_days` o
/// preço é `aging`: recomendável, com aviso "Preço visto em DD/MM, confira na loja".
pub const DEFAULT_MAX_PRICE_AGE_DAYS: u32 = 30;
/// Antecedência com que um preço prestes a vencer (sair da janela de 30 dias) é sinalizado.
pub const PRICE_EXPIRY_WARNING_DAYS: i64 = 10;

/// Situação dos preços do catálogo, da pior condição encontrada para a melhor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceState {
    Current,
    Aging,
    Expiring,
    Stale,
    #[serde(rename = "none")]
    NoPrices,
}

/// Contagens de idade e disponibilidade de todos os registros de preço em um instante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceReport<'a> {
    pub total: usize,
    pub aging: usize,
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
        } else if self.aging > 0 {
            PriceState::Aging
        } else {
            PriceState::Current
        }
    }
}

/// Dados de entrada de um catálogo; `Catalog::new` os valida.
#[derive(Debug, Clone)]
pub struct CatalogParts {
    pub components: Vec<Component>,
    pub kits: Vec<Kit>,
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
            kits: Vec::new(),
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

/// Seleção de preço determinística: vale a oferta utilizável mais barata na moeda pedida.
/// Registros em outras moedas nunca são convertidos nem somados.
#[derive(Debug)]
pub struct Catalog {
    pub components: Vec<Component>,
    pub kits: Vec<Kit>,
    /// Das peças e dos kits: `component_id` é o id de um ou de outro.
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
            kits,
            mut prices,
            format_version,
            updated_at,
            mut state,
            explanation,
            fresh_price_days,
            max_price_age_days,
        } = parts;

        if format_version == Some(0) {
            return Err("catalog format_version must be positive".to_owned());
        }
        validate_price_windows(fresh_price_days, max_price_age_days)?;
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

        for kit in &kits {
            kit.validate(&components)?;
            if !seen.insert(kit.id.as_str()) {
                return Err(format!("duplicate kit id in catalog: {}", kit.id));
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
            kits,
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

    /// Aplica novas janelas de validade ao catálogo carregado (validadas antes da troca).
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

    /// Oferta usada no total: a mais barata entre as que podem ser recomendadas (em estoque e dentro
    /// da validade). Sem nenhuma assim, a mais barata das restantes. No empate, a que tem link de
    /// afiliado; depois, a primeira.
    pub fn price_for(
        &self,
        component_id: &str,
        currency: Currency,
        now_utc_micros: i64,
    ) -> Option<&PriceRecord> {
        self.offer_for(component_id, currency, Buying::default(), now_utc_micros)
    }

    /// `price_for` com o jeito de comprar: no PIX, ou só com vendedor garantido, a mais barata pode
    /// ser outra ou não existir.
    pub fn offer_for(
        &self,
        component_id: &str,
        currency: Currency,
        buying: Buying,
        now_utc_micros: i64,
    ) -> Option<&PriceRecord> {
        self.prices_of(component_id)
            .filter(|price| {
                price.currency == currency
                    && (!buying.store_sold_only || price.from_a_safe_seller())
            })
            .min_by_key(|price| {
                (
                    !self.is_usable(price, now_utc_micros),
                    price.cents_when(buying.pay_with_pix),
                    // Mesma peça pelo mesmo preço: fica o link que paga comissão. Nunca encarece nem muda a ordem dos PCs.
                    !price.affiliate(),
                )
            })
    }

    /// Se a oferta pode ser recomendada: em estoque e dentro da validade.
    fn is_usable(&self, price: &PriceRecord, now_utc_micros: i64) -> bool {
        price.in_stock == Some(true) && !self.is_price_stale(price, now_utc_micros)
    }

    /// Se a peça ou o kit tem alguma oferta em BRL que pode ser recomendada.
    pub fn is_for_sale(&self, id: &str, now_utc_micros: i64) -> bool {
        self.price_for(id, Currency::Brl, now_utc_micros)
            .is_some_and(|price| self.is_usable(price, now_utc_micros))
    }

    /// Se o componente só tem preço fora da moeda pedida. O valor não é convertido nem entra no
    /// total, mas é exposto separadamente de um preço totalmente ausente.
    pub fn has_price_in_other_currency(&self, component_id: &str, currency: Currency) -> bool {
        let mut prices = self.prices_of(component_id).peekable();
        prices.peek().is_some() && prices.all(|price| price.currency != currency)
    }

    /// Validade do preço em relação ao instante `now_utc_micros`.
    ///
    /// A referência é o tempo atual, não o `updated_at` do catálogo: um catálogo antigo não pode
    /// fazer preços antigos parecerem atuais. Uma observação no futuro é erro de dados e não comprova
    /// nada, então entra como `Stale`. Datas inválidas são não avaliáveis (`None`), não vencidas.
    pub fn price_freshness(
        &self,
        price: &PriceRecord,
        now_utc_micros: i64,
    ) -> Option<PriceFreshness> {
        let observed = price.observed_utc_micros()?;
        let age = now_utc_micros - observed;
        if age < 0 || age > i64::from(self.max_price_age_days) * MICROS_PER_DAY {
            Some(PriceFreshness::Stale)
        } else if age > i64::from(self.fresh_price_days) * MICROS_PER_DAY {
            Some(PriceFreshness::Aging)
        } else {
            Some(PriceFreshness::Fresh)
        }
    }

    /// Se o preço passou de `max_price_age_days` (ou está no futuro) e não pode ser recomendado.
    pub fn is_price_stale(&self, price: &PriceRecord, now_utc_micros: i64) -> bool {
        self.price_freshness(price, now_utc_micros) == Some(PriceFreshness::Stale)
    }

    /// Microssegundos até o preço sair da janela; negativo depois disso. `None` se a data é inválida.
    pub fn price_time_left(&self, price: &PriceRecord, now_utc_micros: i64) -> Option<i64> {
        price.observed_utc_micros().map(|observed| {
            observed + i64::from(self.max_price_age_days) * MICROS_PER_DAY - now_utc_micros
        })
    }

    /// Resume idade e disponibilidade de todos os preços no instante `now_utc_micros`.
    pub fn price_report(&self, now_utc_micros: i64) -> PriceReport<'_> {
        let mut report = PriceReport {
            total: self.prices.len(),
            aging: 0,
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
        let warning = PRICE_EXPIRY_WARNING_DAYS * MICROS_PER_DAY;
        for price in &self.prices {
            match self.price_freshness(price, now_utc_micros) {
                Some(PriceFreshness::Stale) => report.stale += 1,
                Some(PriceFreshness::Aging) => {
                    report.aging += 1;
                    if self
                        .price_time_left(price, now_utc_micros)
                        .is_some_and(|left| left <= warning)
                    {
                        report.expiring_soon += 1;
                    }
                }
                Some(PriceFreshness::Fresh) | None => {
                    if self
                        .price_time_left(price, now_utc_micros)
                        .is_some_and(|left| left <= warning)
                    {
                        report.expiring_soon += 1;
                    }
                }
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

pub fn validate_price_windows(
    fresh_price_days: u32,
    max_price_age_days: u32,
) -> Result<(), String> {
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
