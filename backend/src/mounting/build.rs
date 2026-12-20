use std::borrow::Cow;

use crate::domain::compat::RuleCheck;
use crate::domain::component::Component;
use crate::domain::enums::{
    CompatStatus, Currency, FinancialStatus, PriceFreshness, PsuAdequacy, RecommendationStatus,
};
use crate::domain::power::PowerAssessment;
use crate::domain::price::Money;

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
    pub cooler: &'a Component,
    pub case: &'a Component,
    pub compatibility: CompatStatus,
    pub compatibility_notes: Vec<&'static str>,
    pub total: Option<Money>,
    pub currency: Currency,
    pub financial_status: FinancialStatus,
    pub psu_assessment: PowerAssessment<'a>,
    pub checks: Vec<RuleCheck>,
    pub known_subtotal: Money,
    pub missing_price_component_ids: Vec<&'a str>,
    pub stale_price_component_ids: Vec<&'a str>,
    /// Preços entre `fresh_price_days` e `max_price_age_days`: recomendáveis, com aviso.
    pub aging_price_component_ids: Vec<&'a str>,
    /// Pior estado de frescor entre os preços selecionados; `None` sem nenhum preço avaliável.
    pub price_freshness: Option<PriceFreshness>,
    /// `observed_at` do preço mais antigo entre os selecionados, como está no catálogo.
    pub oldest_price_observed_at: Option<&'a str>,
    pub incomparable_price_component_ids: Vec<&'a str>,
    pub spec_conflict_component_ids: Vec<&'a str>,
    /// Peças cujo preço selecionado foi observado com `in_stock: false`. Disponibilidade
    /// desconhecida (`null`) não entra aqui.
    pub out_of_stock_component_ids: Vec<&'a str>,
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
        selected.extend([self.cooler, self.case, self.psu]);
        selected
    }
}

/// Critérios documentados para uma montagem entrar em `configs`.
pub struct Eligibility {
    pub compatibility: CompatStatus,
    pub psu_adequacy: PsuAdequacy,
    pub total_known: bool,
    pub financial_status: FinancialStatus,
    pub has_missing_price: bool,
    pub has_stale_price: bool,
    pub has_incomparable_price: bool,
    pub has_spec_conflict: bool,
    pub has_out_of_stock: bool,
}

impl Eligibility {
    pub fn recommendation_status(&self) -> RecommendationStatus {
        let eligible = self.compatibility == CompatStatus::Confirmed
            && matches!(
                self.psu_adequacy,
                PsuAdequacy::Confirmed | PsuAdequacy::AdequateByModel
            )
            && self.total_known
            && self.financial_status == FinancialStatus::WithinBudget
            && !self.has_missing_price
            && !self.has_stale_price
            && !self.has_incomparable_price
            && !self.has_spec_conflict
            && !self.has_out_of_stock;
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

impl GenerationResult<'_> {
    /// Montagens geradas pela busca, recomendadas e em revisão.
    pub fn generated_total(&self) -> usize {
        self.configs.len()
    }
}
