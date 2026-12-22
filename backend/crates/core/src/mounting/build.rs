use std::borrow::Cow;

use crate::domain::compat::RuleCheck;
use crate::domain::component::{Component, CpuSupport, UnverifiedGpuLength};
use crate::domain::enums::{
    CompatStatus, Currency, FinancialStatus, PriceFreshness, PsuAdequacy, RecommendationStatus,
};
use crate::domain::kit::Kit;
use crate::domain::power::PowerAssessment;
use crate::domain::price::{Money, PriceRecord};

/// O kit que traz parte das peças e a oferta dele que entrou na soma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KitPurchase<'a> {
    pub kit: &'a Kit,
    pub offer: &'a PriceRecord,
    pub freshness: Option<PriceFreshness>,
}

/// Montagem gerada, com estados independentes de compatibilidade, potência e finanças.
///
/// `compatibility` cobre só os componentes. A adequação da fonte fica em `psu_assessment` e nunca
/// entra nessa conta. `recommendation_status` é o resultado combinado documentado no contrato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildConfig<'a> {
    pub id: String,
    pub cpu: &'a Component,
    pub motherboard: &'a Component,
    pub ram: Vec<&'a Component>,
    pub storage: Vec<&'a Component>,
    pub gpu: Option<&'a Component>,
    pub psu: &'a Component,
    /// `None` quando vale o cooler que vem na caixa do processador (`cpu.included_cooler`).
    pub cooler: Option<&'a Component>,
    pub case: &'a Component,
    pub compatibility: CompatStatus,
    /// Nada por confirmar, ou só o que os avisos do kit cobrem.
    pub settled: bool,
    pub compatibility_notes: Vec<&'static str>,
    pub total: Option<Money>,
    pub currency: Currency,
    pub financial_status: FinancialStatus,
    pub psu_assessment: PowerAssessment<'a>,
    pub checks: Vec<RuleCheck>,
    pub known_subtotal: Money,
    pub missing_price_component_ids: Vec<&'a str>,
    pub stale_price_component_ids: Vec<&'a str>,
    pub aging_price_component_ids: Vec<&'a str>,
    pub price_freshness: Option<PriceFreshness>,
    pub oldest_price_observed_at: Option<&'a str>,
    pub unavailable_component_ids: Vec<&'a str>,
    pub availability_unknown_component_ids: Vec<&'a str>,
    pub incomparable_price_component_ids: Vec<&'a str>,
    pub spec_conflict_component_ids: Vec<&'a str>,
    /// Peças selecionadas que a pessoa já tem, na ordem da seleção. Não entram em preço nenhum.
    pub owned_component_ids: Vec<&'a str>,
    /// `None` quando todas as peças são compradas avulsas.
    pub kit: Option<KitPurchase<'a>>,
    /// O que a placa-mãe diz do processador, com a BIOS mínima; `None` sem dado.
    pub cpu_support: Option<&'a CpuSupport>,
    /// Placa de vídeo com comprimento não conferido; `None` sem placa ou com a medida conferida.
    pub gpu_length_unverified: Option<UnverifiedGpuLength>,
    /// A placa de vídeo passa do que o processador acompanha. Só avisa: não muda a recomendação.
    pub gpu_outpaces_cpu: bool,
    pub recommendation_status: RecommendationStatus,
}

impl<'a> BuildConfig<'a> {
    pub const fn psu_adequacy(&self) -> PsuAdequacy {
        self.psu_assessment.adequacy
    }

    /// CPU/GPU selecionadas sem consumo publicado.
    pub fn power_missing_component_ids(&self) -> &[&'a str] {
        &self.psu_assessment.missing_component_ids
    }

    /// Cada componente selecionado, na ordem usada no `id`.
    pub fn selected_components(&self) -> Vec<&'a Component> {
        let mut selected = vec![self.cpu, self.motherboard];
        selected.extend(self.ram.iter().copied());
        selected.extend(self.storage.iter().copied());
        selected.extend(self.gpu);
        selected.extend(self.cooler);
        selected.extend([self.case, self.psu]);
        selected
    }
}

/// Critérios documentados para uma montagem entrar em `configs`.
pub struct Eligibility {
    /// Tudo confirmado, ou com o que falta coberto pelos avisos do kit.
    pub compatible: bool,
    pub psu_adequacy: PsuAdequacy,
    pub total_known: bool,
    pub financial_status: FinancialStatus,
    pub has_missing_price: bool,
    pub has_stale_price: bool,
    pub has_unavailable_offer: bool,
    pub has_unknown_availability: bool,
    pub has_incomparable_price: bool,
    pub has_spec_conflict: bool,
}

impl Eligibility {
    pub fn recommendation_status(&self) -> RecommendationStatus {
        let eligible = self.compatible
            && matches!(
                self.psu_adequacy,
                PsuAdequacy::Confirmed | PsuAdequacy::AdequateByModel
            )
            && self.total_known
            && self.financial_status == FinancialStatus::WithinBudget
            && !self.has_missing_price
            && !self.has_stale_price
            && !self.has_unavailable_offer
            && !self.has_unknown_availability
            && !self.has_incomparable_price
            && !self.has_spec_conflict;
        if eligible {
            RecommendationStatus::Recommended
        } else {
            RecommendationStatus::Review
        }
    }
}

/// Motivo pelo qual uma combinação não virou configuração.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub reason: &'static str,
    pub detail: Cow<'static, str>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenerationResult<'a> {
    pub configs: Vec<BuildConfig<'a>>,
    pub rejected: Vec<Rejection>,
    pub limit_reached: bool,
}
