//! Contratos JSON de saída. A ordem dos campos é parte da resposta observável.

use serde::Serialize;
use serde_json::value::RawValue;

use crate::catalog::{Catalog, PriceReport, PriceState};
use crate::domain::compat::RuleCheck;
use crate::domain::component::{Component, Specs};
use crate::domain::enums::{
    CatalogState, CompatStatus, ComponentType, Currency, FinancialStatus, OfferOrigin, Platform,
    PsuAdequacy, RecommendationStatus,
};
use crate::domain::power::PowerAssessment;
use crate::domain::price::PriceRecord;
use crate::mounting::build::BuildConfig;

#[derive(Serialize)]
pub struct HealthResponse<'a> {
    pub status: &'static str,
    pub catalog_state: CatalogState,
    pub prices: PriceHealthOut<'a>,
    /// `file` ou `database`.
    pub source: &'static str,
    /// Revisão do catálogo servido; `null` no modo arquivo e antes da primeira carga do banco.
    pub catalog_version: Option<i64>,
    /// Situação da leitura do banco; `null` no modo arquivo.
    pub database: Option<DatabaseHealthOut>,
}

/// O que `/health` mostra do banco, sem endereço, usuário nem mensagem interna.
#[derive(Serialize)]
pub struct DatabaseHealthOut {
    pub state: &'static str,
    pub last_refresh_at: Option<String>,
    pub refresh_seconds: u64,
}

#[derive(Serialize)]
pub struct PriceHealthOut<'a> {
    state: PriceState,
    total: usize,
    stale: usize,
    expiring_soon: usize,
    unavailable: usize,
    availability_unknown: usize,
    max_age_days: u32,
    oldest_observed_at: Option<&'a str>,
}

impl<'a> PriceHealthOut<'a> {
    pub const fn new(report: &PriceReport<'a>, max_age_days: u32) -> Self {
        Self {
            state: report.state(),
            total: report.total,
            stale: report.stale,
            expiring_soon: report.expiring_soon,
            unavailable: report.unavailable,
            availability_unknown: report.availability_unknown,
            max_age_days,
            oldest_observed_at: report.oldest_observed_at,
        }
    }
}

#[derive(Serialize)]
pub struct PriceOut<'a> {
    component_id: &'a str,
    store: &'a str,
    price_cents: u64,
    currency: Currency,
    last_updated_iso8601: &'a str,
    source: &'a str,
    url: Option<&'a str>,
    in_stock: Option<bool>,
    note: Option<&'a str>,
    /// Como o preço foi obtido (C-02); `null` quando o catálogo não informa.
    origin: Option<OfferOrigin>,
}

impl<'a> From<&'a PriceRecord> for PriceOut<'a> {
    fn from(price: &'a PriceRecord) -> Self {
        Self {
            component_id: &price.component_id,
            store: &price.store,
            price_cents: price.price_cents,
            currency: price.currency,
            last_updated_iso8601: &price.last_updated_iso8601,
            source: &price.source,
            url: price.url.as_deref(),
            in_stock: price.in_stock,
            note: price.note.as_deref(),
            origin: price.origin,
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
    price_origin: Option<OfferOrigin>,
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
            price_origin: None,
            prices: Vec::new(),
        }
    }

    /// Forma do catálogo: todos os preços e, em destaque, o primeiro em BRL ou, se não houver, o
    /// primeiro registrado.
    pub fn with_prices(component: &'a Component, catalog: &'a Catalog) -> Self {
        let mut out = Self::without_prices(component);
        out.prices = catalog
            .prices_of(&component.id)
            .map(PriceOut::from)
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
            out.price_origin = price.origin;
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
    max_price_age_days: u32,
    explanation: Option<&'a str>,
}

#[derive(Serialize)]
pub struct CatalogResponse<'a> {
    components: Vec<ComponentOut<'a>>,
    catalog: CatalogInfoOut<'a>,
    explanation: Option<&'a str>,
    /// Revisão do catálogo servido; `null` no modo arquivo.
    catalog_version: Option<i64>,
}

impl<'a> CatalogResponse<'a> {
    pub fn versioned(catalog: &'a Catalog, catalog_version: Option<i64>) -> Self {
        Self {
            catalog_version,
            ..Self::from(catalog)
        }
    }
}

impl<'a> From<&'a Catalog> for CatalogResponse<'a> {
    fn from(catalog: &'a Catalog) -> Self {
        Self {
            catalog_version: None,
            components: catalog
                .components
                .iter()
                .map(|component| ComponentOut::with_prices(component, catalog))
                .collect(),
            catalog: CatalogInfoOut {
                state: catalog.state,
                format_version: catalog.format_version,
                updated_at: catalog.updated_at.as_deref(),
                component_count: catalog.components.len(),
                price_count: catalog.prices.len(),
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
    missing_price_component_ids: &'a [&'a str],
    stale_price_component_ids: &'a [&'a str],
    unavailable_component_ids: &'a [&'a str],
    availability_unknown_component_ids: &'a [&'a str],
    incomparable_price_component_ids: &'a [&'a str],
    spec_conflict_component_ids: &'a [&'a str],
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
            missing_price_component_ids: &config.missing_price_component_ids,
            stale_price_component_ids: &config.stale_price_component_ids,
            unavailable_component_ids: &config.unavailable_component_ids,
            availability_unknown_component_ids: &config.availability_unknown_component_ids,
            incomparable_price_component_ids: &config.incomparable_price_component_ids,
            spec_conflict_component_ids: &config.spec_conflict_component_ids,
            power_missing_component_ids: config.power_missing_component_ids(),
        }
    }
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
    /// Revisão do catálogo usado na busca; `null` no modo arquivo.
    pub catalog_version: Option<i64>,
}
