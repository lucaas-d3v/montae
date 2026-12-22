//! As opções em destaque: a mais barata, a equilibrada e a melhor dentro do orçamento.
//!
//! Só montagens recomendadas entram aqui, então compatibilidade, fonte, estoque e validade já foram
//! conferidas. A nota compara montagens entre si e nunca aparece como medição de desempenho: usa a
//! classificação própria de CPU e GPU (`docs/DESEMPENHO.md`) e as capacidades de RAM e SSD.

use serde::Serialize;

use super::generator::{Candidate, Selection};
use crate::domain::component::Component;
use crate::domain::enums::{ComponentType, FinancialStatus, PsuAdequacy};

const GPU_WEIGHT: u32 = 6;
const CPU_WEIGHT: u32 = 2;
const RAM_16_POINTS: u32 = 12;
const STORAGE_480_POINTS: u32 = 8;
const STORAGE_240_POINTS: u32 = 3;
/// Ganho mínimo para sugerir gastar mais: o de uma classe de placa de vídeo.
const UPGRADE_MIN_POINTS: u32 = 6;
/// Rendimento mínimo: pontos ganhos a cada R$ 1.000 a mais. Abaixo disso não vale sugerir.
const UPGRADE_MIN_POINTS_PER_1000_REAIS: u128 = 5;
/// Acima disso a sugestão deixa de ser um passo e vira outro orçamento.
const UPGRADE_MAX_OVER_PERCENT: u128 = 50;
const BALANCED_MIN_RAM_GB: u32 = 16;
const BALANCED_MIN_STORAGE_GB: u32 = 480;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PickKind {
    Cheapest,
    Balanced,
    Best,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick<'c, 'a> {
    pub kind: PickKind,
    pub candidate: &'c Candidate<'a>,
}

fn capacity_gb(component: &Component) -> u32 {
    component
        .specs
        .get("capacity_gb")
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

/// Nota de 0 a 100, ou `None` quando a CPU ou a GPU não tem classificação. Sem GPU, vale zero para
/// vídeo: gráficos integrados não são comparados com placas dedicadas.
pub fn score(selection: &Selection<'_>) -> Option<u32> {
    let cpu = u32::from(selection.cpu.performance_tier?);
    let gpu = match selection.gpu {
        Some(gpu) => u32::from(gpu.performance_tier?),
        None => 0,
    };
    let ram = if capacity_gb(selection.ram) >= 16 {
        RAM_16_POINTS
    } else {
        0
    };
    let storage = match capacity_gb(selection.storage) {
        480.. => STORAGE_480_POINTS,
        240.. => STORAGE_240_POINTS,
        _ => 0,
    };
    Some(gpu * GPU_WEIGHT + cpu * CPU_WEIGHT + ram + storage)
}

/// Escolhe até três montagens, da mais barata para a mais cara. `recommended` vem em ordem crescente de
/// total; por isso, em empate de nota, a primeira encontrada é a mais barata.
///
/// - `Best`: a maior nota.
/// - `Balanced`: a maior nota gastando até a metade do caminho entre a mais barata e a melhor, com pelo
///   menos 16 GB de RAM e 480 GB de SSD.
///
/// Uma opção só aparece se a nota for maior que a da anterior: pagar mais sem ganhar nada não é opção.
pub fn choose<'c, 'a>(recommended: &[&'c Candidate<'a>]) -> Vec<Pick<'c, 'a>> {
    let Some(&cheapest) = recommended.first() else {
        return Vec::new();
    };
    let mut picks = vec![Pick {
        kind: PickKind::Cheapest,
        candidate: cheapest,
    }];
    let scored: Vec<(u32, u128, &'c Candidate<'a>)> = recommended
        .iter()
        .filter_map(|&candidate| {
            Some((
                score(&candidate.selection)?,
                candidate.total_cents?,
                candidate,
            ))
        })
        .collect();
    let top = |limit: u128, accepts: &dyn Fn(&Selection<'_>) -> bool| {
        scored
            .iter()
            .filter(|(_, total, candidate)| *total <= limit && accepts(&candidate.selection))
            .fold(None, |best: Option<&(u32, u128, _)>, item| match best {
                Some(current) if current.0 >= item.0 => best,
                _ => Some(item),
            })
    };
    let floor = score(&cheapest.selection).unwrap_or(0);
    let Some(&(best_score, best_total, best)) = top(u128::MAX, &|_| true) else {
        return picks;
    };
    if best_score <= floor {
        return picks;
    }
    let halfway = cheapest
        .total_cents
        .map_or(0, |low| low + (best_total - low) / 2);
    let roomy = |selection: &Selection<'_>| {
        capacity_gb(selection.ram) >= BALANCED_MIN_RAM_GB
            && capacity_gb(selection.storage) >= BALANCED_MIN_STORAGE_GB
    };
    if let Some(&(balanced_score, _, balanced)) = top(halfway, &roomy)
        && balanced_score > floor
        && balanced_score < best_score
    {
        picks.push(Pick {
            kind: PickKind::Balanced,
            candidate: balanced,
        });
    }
    picks.push(Pick {
        kind: PickKind::Best,
        candidate: best,
    });
    picks
}

/// O próximo passo acima do orçamento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upgrade<'c, 'a> {
    pub candidate: &'c Candidate<'a>,
    /// Quanto o total passa do orçamento.
    pub over_budget_cents: u128,
    /// Categorias que melhoram em relação à melhor opção, na ordem do motor.
    pub improved: Vec<ComponentType>,
}

/// CPU, RAM, SSD e placa de vídeo na mesma régua da nota.
fn levels(selection: &Selection<'_>) -> Option<[(ComponentType, u32); 4]> {
    let gpu = match selection.gpu {
        // Uma placa da classe mais baixa ainda é melhor do que nenhuma.
        Some(gpu) => u32::from(gpu.performance_tier?) + 1,
        None => 0,
    };
    Some([
        (
            ComponentType::Cpu,
            u32::from(selection.cpu.performance_tier?),
        ),
        (ComponentType::Ram, capacity_gb(selection.ram)),
        (ComponentType::Storage, capacity_gb(selection.storage)),
        (ComponentType::Gpu, gpu),
    ])
}

/// Dá para recomendar, fora o orçamento.
fn buyable(candidate: &Candidate<'_>) -> bool {
    candidate.settled
        && matches!(
            candidate.psu_adequacy,
            PsuAdequacy::Confirmed | PsuAdequacy::AdequateByModel
        )
        && candidate.total_cents.is_some()
        && !candidate.has_stale_price
        && !candidate.has_unavailable_offer
        && !candidate.has_unknown_availability
        && !candidate.has_incomparable_price
        && !candidate.has_spec_conflict
}

/// Para uma opção de kit com risco, a montagem sem risco mais barata que não perde em processador, RAM, SSD
/// nem placa de vídeo. Pode passar do orçamento: serve para a pessoa ver quanto o risco economiza.
pub fn without_risk<'c, 'a>(
    pick: &Candidate<'a>,
    candidates: &'c [Candidate<'a>],
) -> Option<&'c Candidate<'a>> {
    pick.kit.filter(|kit| !kit.risks.is_empty())?;
    let wanted = levels(&pick.selection)?;
    candidates
        .iter()
        .filter(|candidate| {
            candidate.kit.is_none_or(|kit| kit.risks.is_empty())
                && buyable(candidate)
                && levels(&candidate.selection).is_some_and(|levels| {
                    levels
                        .iter()
                        .zip(&wanted)
                        .all(|((_, has), (_, wants))| has >= wants)
                })
        })
        .min_by(|left, right| {
            left.total_cents
                .cmp(&right.total_cents)
                .then_with(|| left.id.cmp(&right.id))
        })
}

/// A montagem acima do orçamento que mais rende por real a mais que a `best`, sem piorar processador, RAM,
/// SSD nem placa de vídeo. Só entra a que seria recomendada se o orçamento coubesse.
///
/// A mais barata que melhora algo não serve: sugeriria uma placa fraca por quase o preço de uma boa.
pub fn next_upgrade<'c, 'a>(
    best: &Candidate<'a>,
    others: &[&'c Candidate<'a>],
    budget_cents: u128,
) -> Option<Upgrade<'c, 'a>> {
    let best_levels = levels(&best.selection)?;
    let best_score = score(&best.selection)?;
    let best_total = best.total_cents?;
    let limit = budget_cents.saturating_add(budget_cents / 100 * UPGRADE_MAX_OVER_PERCENT);
    let only_over_budget = |candidate: &Candidate<'_>| {
        candidate.financial_status == FinancialStatus::OverBudget && buyable(candidate)
    };
    let (_, _, candidate) = others
        .iter()
        .filter(|candidate| only_over_budget(candidate))
        .filter_map(|&candidate| {
            let total = candidate.total_cents.filter(|total| *total <= limit)?;
            let extra = total.checked_sub(best_total).filter(|extra| *extra > 0)?;
            let gain = score(&candidate.selection)?
                .checked_sub(best_score)
                .filter(|gain| *gain >= UPGRADE_MIN_POINTS)
                .map(u128::from)?;
            let pays_off = gain * 100_000 >= extra * UPGRADE_MIN_POINTS_PER_1000_REAIS;
            let keeps_everything = levels(&candidate.selection)?
                .iter()
                .zip(&best_levels)
                .all(|((_, new), (_, old))| new >= old);
            (pays_off && keeps_everything).then_some((gain, extra, candidate))
        })
        // Rendimento comparado sem divisão; em empate, o menor gasto e depois o id.
        .min_by(|left, right| {
            (right.0 * left.1)
                .cmp(&(left.0 * right.1))
                .then_with(|| left.1.cmp(&right.1))
                .then_with(|| left.2.id.cmp(&right.2.id))
        })?;
    let improved = levels(&candidate.selection)?
        .iter()
        .zip(&best_levels)
        .filter(|((_, new), (_, old))| new > old)
        .map(|((component_type, _), _)| *component_type)
        .collect();
    Some(Upgrade {
        candidate,
        over_budget_cents: candidate.total_cents?.saturating_sub(budget_cents),
        improved,
    })
}
