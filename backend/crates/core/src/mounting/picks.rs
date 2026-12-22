//! As opções em destaque: a mais barata, a equilibrada e a melhor dentro do orçamento.
//!
//! Só montagens recomendadas entram aqui, então compatibilidade, fonte, estoque e validade já foram
//! conferidas. A nota compara montagens entre si e nunca aparece como medição de desempenho: usa a
//! classificação própria de CPU e GPU (`docs/DESEMPENHO.md`) e as capacidades de RAM e SSD.

use serde::Serialize;

use super::generator::{Candidate, Selection};
use crate::domain::component::Component;

const GPU_WEIGHT: u32 = 6;
const CPU_WEIGHT: u32 = 2;
const RAM_16_POINTS: u32 = 12;
const STORAGE_480_POINTS: u32 = 8;
const STORAGE_240_POINTS: u32 = 3;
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
