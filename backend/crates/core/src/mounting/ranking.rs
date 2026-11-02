use super::build::BuildConfig;
use crate::domain::enums::{CompatStatus, FinancialStatus, PsuAdequacy, RecommendationStatus};

const fn financial_priority(status: FinancialStatus) -> u8 {
    match status {
        FinancialStatus::WithinBudget => 0,
        FinancialStatus::OverBudget => 1,
        FinancialStatus::Indeterminate => 2,
    }
}

const fn psu_priority(adequacy: PsuAdequacy) -> u8 {
    match adequacy {
        PsuAdequacy::Confirmed | PsuAdequacy::AdequateByModel => 0,
        PsuAdequacy::Unknown => 1,
        PsuAdequacy::Insufficient => 2,
    }
}

/// Chave da ordem determinística de recomendação; o `id` desempata.
///
/// Recomendadas vêm primeiro. As demais são agrupadas por compatibilidade, adequação da fonte e
/// estado financeiro. Dentro do grupo, totais conhecidos vêm em ordem crescente e depois por `id`.
/// Total desconhecido nunca é tratado como o menor preço: fica depois dos conhecidos.
///
/// O `score_by_price` do backend anterior vinha depois do total na chave de ordenação. Como ele é
/// função só do total, nunca desempatava nada, e `prefer_lower_price=false` não mudava a ordem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RankKey {
    groups: [u8; 4],
    total_unknown: bool,
    total_cents: u128,
}

impl RankKey {
    pub const fn new(
        recommendation: RecommendationStatus,
        compatibility: CompatStatus,
        psu_adequacy: PsuAdequacy,
        financial: FinancialStatus,
        total_cents: Option<u128>,
    ) -> Self {
        Self {
            groups: [
                !matches!(recommendation, RecommendationStatus::Recommended) as u8,
                !matches!(compatibility, CompatStatus::Confirmed) as u8,
                psu_priority(psu_adequacy),
                financial_priority(financial),
            ],
            total_unknown: total_cents.is_none(),
            total_cents: match total_cents {
                Some(cents) => cents,
                None => 0,
            },
        }
    }
}

pub fn rank_configs(configs: &mut [BuildConfig<'_>]) {
    configs.sort_unstable_by(|left, right| {
        let key = |config: &BuildConfig<'_>| {
            RankKey::new(
                config.recommendation_status,
                config.compatibility,
                config.psu_adequacy(),
                config.financial_status,
                config.total.map(|total| total.amount_cents),
            )
        };
        key(left)
            .cmp(&key(right))
            .then_with(|| left.id.cmp(&right.id))
    });
}
