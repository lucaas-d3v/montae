//! Contratos JSON de saída. A ordem dos campos é parte da resposta observável.

use serde::Serialize;
use serde_json::value::RawValue;

use super::recommend::format_date_br;
use crate::catalog::Catalog;
use crate::domain::compat::RuleCheck;
use crate::domain::component::{Component, Specs};
use crate::domain::enums::{
    CatalogState, CompatStatus, ComponentType, Currency, FinancialStatus, Platform, PriceFreshness,
    PsuAdequacy, RecommendationStatus,
};
use crate::domain::power::PowerAssessment;
use crate::domain::price::{PriceRecord, parse_utc_micros};
use crate::mounting::build::BuildConfig;

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct PriceOut<'a> {
    id: &'a str,
    component_id: &'a str,
    store: &'a str,
    price_cents: u64,
    currency: Currency,
    last_updated_iso8601: &'a str,
    source: &'a str,
    url: Option<&'a str>,
    in_stock: Option<bool>,
    note: Option<&'a str>,
    freshness: Option<PriceFreshness>,
}

impl<'a> PriceOut<'a> {
    fn new(price: &'a PriceRecord, catalog: &Catalog, now_utc_micros: i64) -> Self {
        Self {
            id: &price.id,
            component_id: &price.component_id,
            store: &price.store,
            price_cents: price.price_cents,
            currency: price.currency,
            last_updated_iso8601: &price.last_updated_iso8601,
            source: &price.source,
            url: price.url.as_deref(),
            in_stock: price.in_stock,
            note: price.note.as_deref(),
            freshness: catalog.price_freshness(price, now_utc_micros),
        }
    }
}

#[derive(Serialize)]
pub struct ComponentOut<'a> {
    id: &'a str,
    component_type: ComponentType,
    name: &'a str,
    brand: Option<&'a str>,
    platform: Platform,
    socket: Option<&'a str>,
    specs: &'a Specs,
    notes: Option<&'a str>,
    spec_conflicts: &'a [String],
    image_url: Option<&'a str>,
    image_source_url: Option<&'a str>,
    image_verified_at: Option<&'a str>,
    price_cents: Option<u64>,
    price_currency: Option<Currency>,
    price_store: Option<&'a str>,
    price_source: Option<&'a str>,
    price_url: Option<&'a str>,
    price_updated_at: Option<&'a str>,
    price_in_stock: Option<bool>,
    price_note: Option<&'a str>,
    price_freshness: Option<PriceFreshness>,
    prices: Vec<PriceOut<'a>>,
}

impl<'a> ComponentOut<'a> {
    /// Forma usada dentro de uma montagem: sem preços por componente, como no contrato atual.
    pub fn without_prices(component: &'a Component) -> Self {
        Self {
            id: &component.id,
            component_type: component.component_type,
            name: &component.name,
            brand: component.brand.as_deref(),
            platform: component.platform,
            socket: component.socket.as_deref(),
            specs: &component.specs,
            notes: component.notes.as_deref(),
            spec_conflicts: &component.spec_conflicts,
            image_url: component.image_url.as_deref(),
            image_source_url: component.image_source_url.as_deref(),
            image_verified_at: component.image_verified_at.as_deref(),
            price_cents: None,
            price_currency: None,
            price_store: None,
            price_source: None,
            price_url: None,
            price_updated_at: None,
            price_in_stock: None,
            price_note: None,
            price_freshness: None,
            prices: Vec::new(),
        }
    }

    /// Forma do catálogo: todos os preços e, em destaque, o primeiro em BRL ou, se não houver, o
    /// primeiro registrado.
    pub fn with_prices(
        component: &'a Component,
        catalog: &'a Catalog,
        now_utc_micros: i64,
    ) -> Self {
        let mut out = Self::without_prices(component);
        out.prices = catalog
            .prices_of(&component.id)
            .map(|price| PriceOut::new(price, catalog, now_utc_micros))
            .collect();
        let selected = catalog
            .price_for(&component.id, Currency::Brl)
            .or_else(|| catalog.prices_of(&component.id).next());
        if let Some(price) = selected {
            out.price_cents = Some(price.price_cents);
            out.price_currency = Some(price.currency);
            out.price_store = Some(&price.store);
            out.price_source = Some(&price.source);
            out.price_url = price.url.as_deref();
            out.price_updated_at = Some(&price.last_updated_iso8601);
            out.price_in_stock = price.in_stock;
            out.price_note = price.note.as_deref();
            out.price_freshness = catalog.price_freshness(price, now_utc_micros);
        }
        out
    }
}

#[derive(Serialize)]
pub struct CatalogInfoOut<'a> {
    state: CatalogState,
    format_version: Option<u32>,
    updated_at: Option<&'a str>,
    component_count: usize,
    price_count: usize,
    fresh_price_days: u32,
    max_price_age_days: u32,
    explanation: Option<&'a str>,
}

#[derive(Serialize)]
pub struct CatalogResponse<'a> {
    components: Vec<ComponentOut<'a>>,
    catalog: CatalogInfoOut<'a>,
    explanation: Option<&'a str>,
}

impl<'a> CatalogResponse<'a> {
    /// O frescor de cada preço é avaliado contra `now_utc_micros`, como no motor.
    pub fn at(catalog: &'a Catalog, now_utc_micros: i64) -> Self {
        Self {
            components: catalog
                .components
                .iter()
                .map(|component| ComponentOut::with_prices(component, catalog, now_utc_micros))
                .collect(),
            catalog: CatalogInfoOut {
                state: catalog.state,
                format_version: catalog.format_version,
                updated_at: catalog.updated_at.as_deref(),
                component_count: catalog.components.len(),
                price_count: catalog.prices.len(),
                fresh_price_days: catalog.fresh_price_days,
                max_price_age_days: catalog.max_price_age_days,
                explanation: catalog.explanation.as_deref(),
            },
            explanation: catalog.explanation.as_deref(),
        }
    }
}

#[derive(Serialize)]
pub struct BuildConfigOut<'a> {
    id: &'a str,
    cpu: ComponentOut<'a>,
    motherboard: ComponentOut<'a>,
    ram: Vec<ComponentOut<'a>>,
    storage: Vec<ComponentOut<'a>>,
    gpu: Option<ComponentOut<'a>>,
    psu: ComponentOut<'a>,
    cooler: ComponentOut<'a>,
    case: ComponentOut<'a>,
    compatibility: CompatStatus,
    compatibility_notes: &'a [&'static str],
    compatibility_checks: &'a [RuleCheck],
    psu_adequacy: PsuAdequacy,
    psu_assessment: &'a PowerAssessment<'a>,
    recommendation_status: RecommendationStatus,
    financial_status: FinancialStatus,
    total_price_cents: Option<u128>,
    known_subtotal_cents: u128,
    currency: Currency,
    price_freshness: Option<PriceFreshness>,
    oldest_price_observed_at: Option<&'a str>,
    /// Aviso para conferir o preço na loja, presente quando o pior estado é `aging`.
    price_notice: Option<String>,
    missing_price_component_ids: &'a [&'a str],
    stale_price_component_ids: &'a [&'a str],
    aging_price_component_ids: &'a [&'a str],
    incomparable_price_component_ids: &'a [&'a str],
    spec_conflict_component_ids: &'a [&'a str],
    out_of_stock_component_ids: &'a [&'a str],
    power_missing_component_ids: &'a [&'a str],
}

impl<'a> From<&'a BuildConfig<'a>> for BuildConfigOut<'a> {
    fn from(config: &'a BuildConfig<'a>) -> Self {
        let many = |components: &[&'a Component]| {
            components
                .iter()
                .map(|component| ComponentOut::without_prices(component))
                .collect()
        };
        Self {
            id: &config.id,
            cpu: ComponentOut::without_prices(config.cpu),
            motherboard: ComponentOut::without_prices(config.motherboard),
            ram: many(&config.ram),
            storage: many(&config.storage),
            gpu: config.gpu.map(ComponentOut::without_prices),
            psu: ComponentOut::without_prices(config.psu),
            cooler: ComponentOut::without_prices(config.cooler),
            case: ComponentOut::without_prices(config.case),
            compatibility: config.compatibility,
            compatibility_notes: &config.compatibility_notes,
            compatibility_checks: &config.checks,
            psu_adequacy: config.psu_adequacy(),
            psu_assessment: &config.psu_assessment,
            recommendation_status: config.recommendation_status,
            financial_status: config.financial_status,
            total_price_cents: config.total.map(|total| total.amount_cents),
            known_subtotal_cents: config.known_subtotal.amount_cents,
            currency: config.currency,
            price_freshness: config.price_freshness,
            oldest_price_observed_at: config.oldest_price_observed_at,
            price_notice: price_notice(config),
            missing_price_component_ids: &config.missing_price_component_ids,
            stale_price_component_ids: &config.stale_price_component_ids,
            aging_price_component_ids: &config.aging_price_component_ids,
            incomparable_price_component_ids: &config.incomparable_price_component_ids,
            spec_conflict_component_ids: &config.spec_conflict_component_ids,
            out_of_stock_component_ids: &config.out_of_stock_component_ids,
            power_missing_component_ids: config.power_missing_component_ids(),
        }
    }
}

/// "Preço visto em DD/MM/AAAA — confira na loja.", com a data do preço mais antigo, quando a
/// montagem tem preço `aging`. Preço `stale` já aparece em `review_reasons`.
fn price_notice(config: &BuildConfig<'_>) -> Option<String> {
    if config.price_freshness != Some(PriceFreshness::Aging) {
        return None;
    }
    let observed = parse_utc_micros(config.oldest_price_observed_at?)?;
    Some(format!(
        "Preço visto em {} — confira na loja.",
        format_date_br(observed)
    ))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewReasonOut {
    pub code: &'static str,
    pub message: String,
    pub rule: Option<&'static str>,
    pub component_ids: Vec<String>,
}

#[derive(Serialize)]
pub struct ReviewCandidateOut<'a> {
    #[serde(flatten)]
    pub config: BuildConfigOut<'a>,
    pub review_reasons: Vec<ReviewReasonOut>,
}

#[derive(Serialize)]
pub struct PageInfoOut {
    /// O contrato aceita páginas de qualquer tamanho e as devolve como vieram; por isso, decimal cru.
    pub page: Box<RawValue>,
    pub page_size: u64,
    pub total: u64,
    pub total_pages: u64,
    pub has_next: bool,
    pub next_page: Option<u64>,
}

#[derive(Serialize)]
pub struct MountRecommendResponse<'a> {
    pub configs: Vec<BuildConfigOut<'a>>,
    pub configs_pagination: PageInfoOut,
    pub review_candidates: Vec<ReviewCandidateOut<'a>>,
    pub review_candidates_pagination: PageInfoOut,
    pub explanation: Option<String>,
    /// Montagens geradas pela busca: recomendadas mais as em revisão.
    pub generated_total: u64,
    /// A busca parou no limite de combinações e parte do produto não foi visitada.
    pub limit_reached: bool,
}
