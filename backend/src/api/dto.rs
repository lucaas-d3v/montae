//! Contratos JSON de saída. A ordem dos campos é parte da resposta observável.

use serde::Serialize;
use serde_json::value::RawValue;

use super::recommend::format_day_month_br;
use crate::catalog::{Catalog, PriceReport, PriceState};
use crate::domain::compat::RuleCheck;
use crate::domain::component::{Component, CpuSupport, IncludedCooler, Specs, UnverifiedGpuLength};
use crate::domain::enums::{
    BuildStatus, CatalogState, CompatStatus, ComponentType, Currency, FinancialStatus, OfferOrigin,
    Platform, PriceFreshness, PsuAdequacy, RecommendationStatus, SoldBy,
};
use crate::domain::kit::Kit;
use crate::domain::mount::Buying;
use crate::domain::power::PowerAssessment;
use crate::domain::price::{PriceRecord, parse_utc_micros};
use crate::mounting::build::BuildConfig;
use crate::mounting::generator::build_status;
use crate::mounting::picks::PickKind;

#[derive(Serialize)]
pub struct HealthResponse<'a> {
    pub status: &'static str,
    pub catalog_state: CatalogState,
    pub prices: PriceHealthOut<'a>,
}

#[derive(Serialize)]
pub struct PriceHealthOut<'a> {
    state: PriceState,
    total: usize,
    aging: usize,
    stale: usize,
    expiring_soon: usize,
    unavailable: usize,
    availability_unknown: usize,
    fresh_days: u32,
    max_age_days: u32,
    oldest_observed_at: Option<&'a str>,
}

impl<'a> PriceHealthOut<'a> {
    pub const fn new(report: &PriceReport<'a>, fresh_days: u32, max_age_days: u32) -> Self {
        Self {
            state: report.state(),
            total: report.total,
            aging: report.aging,
            stale: report.stale,
            expiring_soon: report.expiring_soon,
            unavailable: report.unavailable,
            availability_unknown: report.availability_unknown,
            fresh_days,
            max_age_days,
            oldest_observed_at: report.oldest_observed_at,
        }
    }
}

#[derive(Serialize)]
pub struct PriceOut<'a> {
    id: &'a str,
    component_id: &'a str,
    store: &'a str,
    price_cents: u64,
    pix_price_cents: Option<u64>,
    import_tax_cents: Option<u64>,
    currency: Currency,
    last_updated_iso8601: &'a str,
    freshness: Option<PriceFreshness>,
    source: &'a str,
    url: Option<&'a str>,
    in_stock: Option<bool>,
    note: Option<&'a str>,
    /// Como o preço foi obtido (C-02); `null` quando o catálogo não informa.
    origin: Option<OfferOrigin>,
    sold_by: Option<SoldBy>,
    /// Nome do vendedor parceiro; `null` quando é a própria loja ou o catálogo não informa.
    seller: Option<&'a str>,
}

impl<'a> PriceOut<'a> {
    fn from_record(price: &'a PriceRecord, catalog: &Catalog, now_utc_micros: i64) -> Self {
        Self::new(price, catalog.price_freshness(price, now_utc_micros))
    }

    fn new(price: &'a PriceRecord, freshness: Option<PriceFreshness>) -> Self {
        Self {
            id: &price.id,
            component_id: &price.component_id,
            store: &price.store,
            price_cents: price.price_cents,
            pix_price_cents: price.pix_price_cents,
            import_tax_cents: price.import_tax_cents,
            currency: price.currency,
            last_updated_iso8601: &price.last_updated_iso8601,
            freshness,
            source: &price.source,
            url: price.url.as_deref(),
            in_stock: price.in_stock,
            note: price.note.as_deref(),
            origin: price.origin,
            sold_by: price.sold_by,
            seller: price.seller.as_deref(),
        }
    }
}

#[derive(Serialize)]
pub struct ComponentOut<'a> {
    id: &'a str,
    component_type: ComponentType,
    name: &'a str,
    /// Nome curto para listas; igual a `name` quando o catálogo não tem um.
    short_name: &'a str,
    brand: Option<&'a str>,
    platform: Platform,
    socket: Option<&'a str>,
    specs: &'a Specs,
    notes: Option<&'a str>,
    spec_conflicts: &'a [String],
    image_url: Option<&'a str>,
    image_source_url: Option<&'a str>,
    image_verified_at: Option<&'a str>,
    /// Cooler que vem na caixa; só processadores.
    included_cooler: Option<&'a IncludedCooler>,
    /// Só memória: o id do pente de que este item são dois iguais.
    pair_of: Option<&'a str>,
    /// Kits do catálogo que trazem esta peça.
    kit_ids: Vec<&'a str>,
    /// O que dá para fazer hoje com a peça; `null` dentro de uma montagem.
    build_status: Option<BuildStatus>,
    /// Id da oferta em destaque, para `/r/{price_id}`.
    price_id: Option<&'a str>,
    /// A oferta que o motor usa quando a pessoa paga no PIX; pode ser de outra loja.
    pix_price_id: Option<&'a str>,
    /// As mesmas duas, só entre as ofertas da própria loja; `null` quando ela não vende a peça.
    store_price_id: Option<&'a str>,
    store_pix_price_id: Option<&'a str>,
    price_cents: Option<u64>,
    pix_price_cents: Option<u64>,
    import_tax_cents: Option<u64>,
    price_currency: Option<Currency>,
    price_store: Option<&'a str>,
    price_source: Option<&'a str>,
    price_url: Option<&'a str>,
    price_updated_at: Option<&'a str>,
    price_freshness: Option<PriceFreshness>,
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
            short_name: component.display_name(),
            brand: component.brand.as_deref(),
            platform: component.platform,
            socket: component.socket.as_deref(),
            specs: &component.specs,
            notes: component.notes.as_deref(),
            spec_conflicts: &component.spec_conflicts,
            image_url: component.image_url.as_deref(),
            image_source_url: component.image_source_url.as_deref(),
            image_verified_at: component.image_verified_at.as_deref(),
            included_cooler: component.included_cooler.as_ref(),
            pair_of: component.pair_of.as_deref(),
            kit_ids: Vec::new(),
            build_status: None,
            price_id: None,
            pix_price_id: None,
            store_price_id: None,
            store_pix_price_id: None,
            price_cents: None,
            pix_price_cents: None,
            import_tax_cents: None,
            price_currency: None,
            price_store: None,
            price_source: None,
            price_url: None,
            price_updated_at: None,
            price_freshness: None,
            price_in_stock: None,
            price_note: None,
            price_origin: None,
            prices: Vec::new(),
        }
    }

    /// Forma do catálogo: todos os preços e, em destaque, a oferta que o motor soma em BRL ou, se
    /// não houver, a primeira registrada.
    pub fn with_prices(
        component: &'a Component,
        catalog: &'a Catalog,
        now_utc_micros: i64,
    ) -> Self {
        let mut out = Self::without_prices(component);
        out.prices = catalog
            .prices_of(&component.id)
            .map(|price| PriceOut::from_record(price, catalog, now_utc_micros))
            .collect();
        out.kit_ids = catalog
            .kits
            .iter()
            .filter(|kit| kit.contains(&component.id))
            .map(|kit| kit.id.as_str())
            .collect();
        out.build_status = Some(build_status(catalog, component, now_utc_micros));
        let selected = catalog
            .price_for(&component.id, Currency::Brl, now_utc_micros)
            .or_else(|| catalog.prices_of(&component.id).next());
        if let Some(price) = selected {
            out.price_id = Some(&price.id);
            let offer = |pay_with_pix, store_sold_only| {
                let buying = Buying {
                    pay_with_pix,
                    store_sold_only,
                };
                catalog
                    .offer_for(&component.id, Currency::Brl, buying, now_utc_micros)
                    .map(|offer| offer.id.as_str())
            };
            out.pix_price_id = offer(true, false);
            out.store_price_id = offer(false, true);
            out.store_pix_price_id = offer(true, true);
            out.price_cents = Some(price.price_cents);
            out.pix_price_cents = price.pix_price_cents;
            out.import_tax_cents = price.import_tax_cents;
            out.price_currency = Some(price.currency);
            out.price_store = Some(&price.store);
            out.price_source = Some(&price.source);
            out.price_url = price.url.as_deref();
            out.price_updated_at = Some(&price.last_updated_iso8601);
            out.price_freshness = catalog.price_freshness(price, now_utc_micros);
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
    fresh_price_days: u32,
    max_price_age_days: u32,
    explanation: Option<&'a str>,
}

/// Um kit do catálogo, com todas as ofertas dele.
#[derive(Serialize)]
pub struct KitOut<'a> {
    id: &'a str,
    name: &'a str,
    component_ids: &'a [String],
    /// O que saber antes de comprar; a interface mostra todos antes do total.
    risks: &'a [String],
    /// Os mesmos avisos em poucas palavras, para lugar sem espaço; `null` sem risco.
    risk_summary: Option<&'a str>,
    /// A oferta que o motor usa em BRL; `null` sem nenhuma.
    price_id: Option<&'a str>,
    prices: Vec<PriceOut<'a>>,
}

impl<'a> KitOut<'a> {
    fn at(kit: &'a Kit, catalog: &'a Catalog, now_utc_micros: i64) -> Self {
        Self {
            id: &kit.id,
            name: &kit.name,
            component_ids: &kit.component_ids,
            risks: &kit.risks,
            risk_summary: kit.risk_summary.as_deref(),
            price_id: catalog
                .price_for(&kit.id, Currency::Brl, now_utc_micros)
                .map(|price| price.id.as_str()),
            prices: catalog
                .prices_of(&kit.id)
                .map(|price| PriceOut::from_record(price, catalog, now_utc_micros))
                .collect(),
        }
    }
}

/// O kit de uma montagem, com a oferta que entrou na soma.
#[derive(Serialize)]
pub struct BuildKitOut<'a> {
    id: &'a str,
    name: &'a str,
    component_ids: &'a [String],
    /// O que saber antes de comprar; a interface mostra todos antes do total.
    risks: &'a [String],
    /// Os mesmos avisos em poucas palavras, para lugar sem espaço; `null` sem risco.
    risk_summary: Option<&'a str>,
    offer: PriceOut<'a>,
}

#[derive(Serialize)]
pub struct CatalogResponse<'a> {
    components: Vec<ComponentOut<'a>>,
    kits: Vec<KitOut<'a>>,
    catalog: CatalogInfoOut<'a>,
    explanation: Option<&'a str>,
}

impl<'a> CatalogResponse<'a> {
    pub fn at(catalog: &'a Catalog, now_utc_micros: i64) -> Self {
        Self {
            components: catalog
                .components
                .iter()
                .map(|component| ComponentOut::with_prices(component, catalog, now_utc_micros))
                .collect(),
            kits: catalog
                .kits
                .iter()
                .map(|kit| KitOut::at(kit, catalog, now_utc_micros))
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

fn is_empty_ids(ids: &[&str]) -> bool {
    ids.is_empty()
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
    /// `null` quando vale o cooler que vem na caixa do processador (`cpu.included_cooler`).
    cooler: Option<ComponentOut<'a>>,
    case: ComponentOut<'a>,
    compatibility: CompatStatus,
    compatibility_notes: &'a [&'static str],
    compatibility_checks: &'a [RuleCheck],
    /// O que a lista da placa-mãe diz do processador; `min_bios` precisa chegar a quem compra.
    cpu_support: Option<&'a CpuSupport>,
    /// Falta medida para conferir a placa de vídeo no gabinete; a interface precisa avisar.
    gpu_length_unverified: Option<UnverifiedGpuLength>,
    /// A placa de vídeo passa do que o processador acompanha; a interface precisa avisar.
    gpu_outpaces_cpu: bool,
    psu_adequacy: PsuAdequacy,
    psu_assessment: &'a PowerAssessment<'a>,
    recommendation_status: RecommendationStatus,
    financial_status: FinancialStatus,
    total_price_cents: Option<u128>,
    known_subtotal_cents: u128,
    currency: Currency,
    price_freshness: Option<PriceFreshness>,
    oldest_price_observed_at: Option<&'a str>,
    price_notice: Option<String>,
    missing_price_component_ids: &'a [&'a str],
    stale_price_component_ids: &'a [&'a str],
    aging_price_component_ids: &'a [&'a str],
    unavailable_component_ids: &'a [&'a str],
    availability_unknown_component_ids: &'a [&'a str],
    incomparable_price_component_ids: &'a [&'a str],
    spec_conflict_component_ids: &'a [&'a str],
    power_missing_component_ids: &'a [&'a str],
    /// Peças que a pessoa já tem nesta montagem; omitido quando nenhuma foi pedida, para a
    /// resposta sem `owned_component_ids` continuar idêntica à de antes.
    #[serde(skip_serializing_if = "is_empty_ids")]
    owned_component_ids: &'a [&'a str],
    /// O kit que traz parte das peças, comprado no lugar delas; `null` com todas avulsas.
    kit: Option<BuildKitOut<'a>>,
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
            cooler: config.cooler.map(ComponentOut::without_prices),
            case: ComponentOut::without_prices(config.case),
            compatibility: config.compatibility,
            compatibility_notes: &config.compatibility_notes,
            compatibility_checks: &config.checks,
            cpu_support: config.cpu_support,
            gpu_length_unverified: config.gpu_length_unverified,
            gpu_outpaces_cpu: config.gpu_outpaces_cpu,
            psu_adequacy: config.psu_adequacy(),
            psu_assessment: &config.psu_assessment,
            recommendation_status: config.recommendation_status,
            financial_status: config.financial_status,
            total_price_cents: config.total.map(|total| total.amount_cents),
            known_subtotal_cents: config.known_subtotal.amount_cents,
            currency: config.currency,
            price_freshness: config.price_freshness,
            oldest_price_observed_at: config.oldest_price_observed_at,
            price_notice: (config.price_freshness == Some(PriceFreshness::Aging))
                .then_some(config.oldest_price_observed_at)
                .flatten()
                .and_then(parse_utc_micros)
                .map(|micros| {
                    format!(
                        "Preço visto em {}, confira na loja",
                        format_day_month_br(micros)
                    )
                }),
            missing_price_component_ids: &config.missing_price_component_ids,
            stale_price_component_ids: &config.stale_price_component_ids,
            aging_price_component_ids: &config.aging_price_component_ids,
            unavailable_component_ids: &config.unavailable_component_ids,
            availability_unknown_component_ids: &config.availability_unknown_component_ids,
            incomparable_price_component_ids: &config.incomparable_price_component_ids,
            spec_conflict_component_ids: &config.spec_conflict_component_ids,
            power_missing_component_ids: config.power_missing_component_ids(),
            owned_component_ids: &config.owned_component_ids,
            kit: config.kit.map(|purchase| BuildKitOut {
                id: &purchase.kit.id,
                name: &purchase.kit.name,
                component_ids: &purchase.kit.component_ids,
                risks: &purchase.kit.risks,
                risk_summary: purchase.kit.risk_summary.as_deref(),
                offer: PriceOut::new(purchase.offer, purchase.freshness),
            }),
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
pub struct WithoutRiskOut<'a> {
    pub component_ids: Vec<&'a str>,
    pub total_price_cents: u128,
}

#[derive(Serialize)]
pub struct PickOut<'a> {
    pub kind: PickKind,
    pub config: BuildConfigOut<'a>,
    /// Só em opção de kit com risco: a mais barata sem risco que não perde em nada. Pode passar do orçamento.
    pub without_risk: Option<WithoutRiskOut<'a>>,
}

/// Quanto falta para uma montagem melhor em tudo ou igual à melhor opção.
#[derive(Serialize)]
pub struct NextUpgradeOut<'a> {
    pub config: BuildConfigOut<'a>,
    pub over_budget_cents: u128,
    /// O que melhora: `cpu`, `ram`, `storage` ou `gpu`.
    pub improved: &'a [ComponentType],
}

/// A melhor opção com o mesmo orçamento pago no PIX, quando ela rende mais que a do cartão.
#[derive(Serialize)]
pub struct PixUpgradeOut<'a> {
    /// Com `total_price_cents` no PIX.
    pub config: BuildConfigOut<'a>,
    pub improved: &'a [ComponentType],
    pub reduced: &'a [ComponentType],
}

#[derive(Serialize)]
pub struct MountRecommendResponse<'a> {
    /// Até três opções em destaque, da mais barata para a mais cara.
    pub picks: Vec<PickOut<'a>>,
    /// Só quando nada cabe no orçamento: a montagem recomendável mais barata do catálogo.
    pub cheapest_available: Option<BuildConfigOut<'a>>,
    /// A montagem mais barata que cabe, quando ela não serve de destaque.
    pub cheapest_within_budget: Option<BuildConfigOut<'a>>,
    /// O passo seguinte à melhor opção, quando existe um perto do orçamento.
    pub next_upgrade: Option<NextUpgradeOut<'a>>,
    /// Sempre `null` quando o pedido já é no PIX.
    pub pix_upgrade: Option<PixUpgradeOut<'a>>,
    pub configs: Vec<BuildConfigOut<'a>>,
    pub configs_pagination: PageInfoOut,
    pub review_candidates: Vec<ReviewCandidateOut<'a>>,
    pub review_candidates_pagination: PageInfoOut,
    /// A busca parou no limite de combinações: `review_candidates` pode estar incompleta. As
    /// recomendadas são percorridas primeiro.
    pub limit_reached: bool,
    pub explanation: Option<String>,
}
