//! As opções em destaque: a mais barata, a equilibrada e a melhor dentro do orçamento.
//!
//! Só montagens recomendadas entram aqui, então compatibilidade, fonte, estoque e validade já foram
//! conferidas. A nota compara montagens entre si e nunca aparece como medição de desempenho: usa a
//! classificação própria de CPU e GPU (`docs/DESEMPENHO.md`) e as capacidades de RAM e SSD.

use serde::Serialize;

use super::generator::{Candidate, Selection};
use crate::domain::component::Component;
use crate::domain::enums::{ComponentType, FinancialStatus, PsuAdequacy, Usage};

/// Quanto cada parte vale na nota, que vai de 0 a 100 (`docs/DESEMPENHO.md`).
struct Weights {
    /// Por ponto da classificação, de 0 a 10.
    gpu: u32,
    cpu: u32,
    ram_16: u32,
    storage_480: u32,
    storage_240: u32,
}

const fn weights(usage: Usage) -> Weights {
    match usage {
        Usage::Games => Weights {
            gpu: 6,
            cpu: 2,
            ram_16: 12,
            storage_480: 8,
            storage_240: 3,
        },
        // Navegador, planilha e aula em vídeo não usam placa de vídeo: ela só entra se o processador não
        // tem vídeo integrado.
        Usage::Work => Weights {
            gpu: 0,
            cpu: 6,
            ram_16: 24,
            storage_480: 16,
            storage_240: 8,
        },
    }
}

/// Ganho mínimo para sugerir gastar mais: o de uma classe de placa de vídeo.
const UPGRADE_MIN_POINTS: u32 = 6;
/// Rendimento mínimo: pontos ganhos a cada R$ 1.000 a mais. Abaixo disso não vale sugerir.
const UPGRADE_MIN_POINTS_PER_1000_REAIS: u128 = 5;
/// Acima disso a sugestão deixa de ser um passo e vira outro orçamento.
const UPGRADE_MAX_OVER_PERCENT: u128 = 50;
/// Quanto cada ponto a mais pode custar na `Best`. Sem esse teto, a R$ 10.000 ela trocava uma montagem por
/// outra R$ 2.972 mais cara e com placa de vídeo pior, por 2 pontos.
const MAX_CENTS_PER_POINT: i128 = 100_000;
const BALANCED_MIN_RAM_GB: u32 = 16;
const BALANCED_MIN_STORAGE_GB: u32 = 480;

/// Até quantos níveis acima do processador a placa de vídeo ainda rende por inteiro. O que passa disso não
/// soma pontos: senão, uma placa cara compensaria um processador que a segura. E um par assim só vira destaque
/// quando a pessoa já tem ou fixou as peças (`docs/DESEMPENHO.md`).
const GPU_LEVELS_ABOVE_CPU: u32 = 4;

/// Até que nível a placa de vídeo conta com menos de 16 GB de RAM. As placas atuais (7 ou mais) engasgam com 8 GB,
/// e a nota trocava a memória por elas (`docs/DESEMPENHO.md`).
const GPU_LEVEL_WITH_LITTLE_RAM: u32 = 6;

/// Abaixo disso, o Windows e um jogo grande já enchem o SSD (`docs/DESEMPENHO.md`).
const MIN_STORAGE_GB: u32 = 240;

fn has_min_storage(candidate: &Candidate<'_>) -> bool {
    capacity_gb(candidate.selection.storage) >= MIN_STORAGE_GB
}

/// Tira dos destaques o SSD pequeno que a pessoa não precisa aceitar: o que custa tanto quanto ou mais que outro PC
/// com o mínimo e, em Jogos, todo o que vem com placa de vídeo. Se o orçamento não dá para nenhum com o mínimo, ou só
/// para um em que a placa passa do processador, nada sai. `candidates` vem em ordem crescente de total.
fn enough_storage<'c, 'a>(
    candidates: &[&'c Candidate<'a>],
    usage: Usage,
) -> Vec<&'c Candidate<'a>> {
    let none_keeps_up = candidates.iter().all(|candidate| outpaced(candidate));
    let first = candidates.iter().position(|candidate| {
        has_min_storage(candidate) && (none_keeps_up || !outpaced(candidate))
    });
    let keeps = |index: usize, candidate: &Candidate<'_>| {
        let plays = usage == Usage::Games && candidate.selection.gpu.is_some();
        has_min_storage(candidate) || first.is_none_or(|first| index < first && !plays)
    };
    candidates
        .iter()
        .enumerate()
        .filter(|(index, candidate)| keeps(*index, candidate))
        .map(|(_, candidate)| *candidate)
        .collect()
}

/// A placa de vídeo passa do limite do processador, então parte do que ela custa não vira desempenho.
/// `false` sem classificação de alguma das duas: não há o que afirmar.
pub(super) fn gpu_outpaces_cpu(cpu: &Component, gpu: &Component) -> bool {
    match (cpu.performance_tier, gpu.performance_tier) {
        (Some(cpu), Some(gpu)) => u32::from(gpu) > u32::from(cpu) + GPU_LEVELS_ABOVE_CPU,
        _ => false,
    }
}

/// Uma montagem em que [`gpu_outpaces_cpu`] vale.
pub(super) fn outpaced(candidate: &Candidate<'_>) -> bool {
    let selection = &candidate.selection;
    selection
        .gpu
        .is_some_and(|gpu| gpu_outpaces_cpu(selection.cpu, gpu))
}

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
pub fn score(selection: &Selection<'_>, usage: Usage) -> Option<u32> {
    let weights = weights(usage);
    let cpu = u32::from(selection.cpu.performance_tier?);
    let gpu = match selection.gpu {
        Some(gpu) => u32::from(gpu.performance_tier?).min(cpu + GPU_LEVELS_ABOVE_CPU),
        None => 0,
    };
    let (gpu, ram) = if capacity_gb(selection.ram) >= 16 {
        (gpu, weights.ram_16)
    } else {
        (gpu.min(GPU_LEVEL_WITH_LITTLE_RAM), 0)
    };
    let storage = match capacity_gb(selection.storage) {
        480.. => weights.storage_480,
        240.. => weights.storage_240,
        _ => 0,
    };
    Some(gpu * weights.gpu + cpu * weights.cpu + ram + storage)
}

/// A montagem mais barata em que o processador acompanha a placa de vídeo; sem nenhuma, a mais barata.
/// `candidates` vem em ordem crescente de total.
pub fn cheapest<'c, 'a>(candidates: &[&'c Candidate<'a>]) -> Option<&'c Candidate<'a>> {
    candidates
        .iter()
        .find(|candidate| !outpaced(candidate))
        .or_else(|| candidates.first())
        .copied()
}

/// Escolhe até três montagens, da mais barata para a mais cara. `recommended` vem em ordem crescente de
/// total; por isso, em empate, a primeira encontrada é a mais barata.
///
/// - `Cheapest`: o menor total.
/// - `Best`: a maior nota, desde que cada ponto a mais custe até `MAX_CENTS_PER_POINT`.
/// - `Balanced`: com pelo menos 16 GB de RAM e 480 GB de SSD, a que mais passa da nota que o mesmo gasto daria
///   no caminho reto entre a mais barata e a melhor. Abaixo dessa reta, seria pior negócio que a melhor.
///
/// Montagem com placa de vídeo além do processador só entra se não houver outra: é o caso de quem já tem ou
/// fixou essas peças. Uma opção só aparece se a nota for maior que a da anterior: pagar mais sem ganhar nada
/// não é opção.
pub fn choose<'c, 'a>(recommended: &[&'c Candidate<'a>], usage: Usage) -> Vec<Pick<'c, 'a>> {
    let recommended = enough_storage(recommended, usage);
    let Some(cheapest) = cheapest(&recommended) else {
        return Vec::new();
    };
    let mut picks = vec![Pick {
        kind: PickKind::Cheapest,
        candidate: cheapest,
    }];
    let measure = |candidate: &'c Candidate<'a>| {
        let points = i128::from(score(&candidate.selection, usage)?);
        let cents = i128::try_from(candidate.total_cents?).ok()?;
        Some((points, cents, candidate))
    };
    let Some((floor, low, _)) = measure(cheapest) else {
        return picks;
    };
    let none_keeps_up = outpaced(cheapest);
    let options: Vec<(i128, i128, &'c Candidate<'a>)> = recommended
        .iter()
        .filter(|candidate| none_keeps_up || !outpaced(candidate))
        .filter_map(|&candidate| measure(candidate))
        .filter(|(points, _, _)| *points > floor)
        .collect();
    // O primeiro dos maiores: `max_by_key` ficaria com o último, o mais caro.
    let top = |value: &dyn Fn(i128, i128) -> i128,
               accepts: &dyn Fn(i128, &Selection<'_>) -> bool| {
        options
            .iter()
            .filter(|(points, _, candidate)| accepts(*points, &candidate.selection))
            .min_by_key(|(points, cents, _)| std::cmp::Reverse(value(*points, *cents)))
            .copied()
    };
    let worth = |points: i128, cents: i128| points * MAX_CENTS_PER_POINT - cents;
    let Some((best_points, best_cents, best)) = top(&worth, &|_, _| true)
        .filter(|(points, cents, _)| worth(*points, *cents) > worth(floor, low))
    else {
        return picks;
    };
    let above_the_line = |points: i128, cents: i128| {
        (points - floor) * (best_cents - low) - (best_points - floor) * (cents - low)
    };
    let roomy = |points: i128, selection: &Selection<'_>| {
        points < best_points
            && capacity_gb(selection.ram) >= BALANCED_MIN_RAM_GB
            && capacity_gb(selection.storage) >= BALANCED_MIN_STORAGE_GB
    };
    if let Some((points, cents, balanced)) = top(&above_the_line, &roomy)
        && above_the_line(points, cents) > 0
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
fn levels(selection: &Selection<'_>, usage: Usage) -> Option<[(ComponentType, u32); 4]> {
    let gpu = match selection.gpu {
        // Fora dos jogos, trocar ou perder a placa de vídeo não é piorar.
        _ if usage == Usage::Work => 0,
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
    usage: Usage,
) -> Option<&'c Candidate<'a>> {
    pick.kit.filter(|kit| !kit.risks.is_empty())?;
    let wanted = levels(&pick.selection, usage)?;
    candidates
        .iter()
        .filter(|candidate| {
            candidate.kit.is_none_or(|kit| kit.risks.is_empty())
                && buyable(candidate)
                && levels(&candidate.selection, usage).is_some_and(|levels| {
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
/// SSD nem placa de vídeo. Só entra a que seria recomendada se o orçamento coubesse, e nunca com uma placa de
/// vídeo além do processador, a não ser que a `best` já tenha as mesmas duas peças.
///
/// A mais barata que melhora algo não serve: sugeriria uma placa fraca por quase o preço de uma boa.
pub fn next_upgrade<'c, 'a>(
    best: &Candidate<'a>,
    others: &[&'c Candidate<'a>],
    budget_cents: u128,
    usage: Usage,
) -> Option<Upgrade<'c, 'a>> {
    let best_levels = levels(&best.selection, usage)?;
    let best_score = score(&best.selection, usage)?;
    let best_total = best.total_cents?;
    let limit = budget_cents.saturating_add(budget_cents / 100 * UPGRADE_MAX_OVER_PERCENT);
    let only_over_budget = |candidate: &Candidate<'_>| {
        candidate.financial_status == FinancialStatus::OverBudget && buyable(candidate)
    };
    let keeps_up = |candidate: &Candidate<'_>| {
        let (new, old) = (&candidate.selection, &best.selection);
        !outpaced(candidate) || (new.cpu.id == old.cpu.id && new.gpu == old.gpu)
    };
    let eligible = |candidate: &Candidate<'_>| only_over_budget(candidate) && keeps_up(candidate);
    // O próximo passo segue o mesmo mínimo de SSD, a não ser que a pessoa tenha fixado um menor.
    let any_min_storage = others.iter().any(|c| has_min_storage(c) && eligible(c));
    let (_, _, candidate) = others
        .iter()
        .filter(|candidate| eligible(candidate))
        .filter(|candidate| has_min_storage(candidate) || !any_min_storage)
        .filter_map(|&candidate| {
            let total = candidate.total_cents.filter(|total| *total <= limit)?;
            let extra = total.checked_sub(best_total).filter(|extra| *extra > 0)?;
            let gain = score(&candidate.selection, usage)?
                .checked_sub(best_score)
                .filter(|gain| *gain >= UPGRADE_MIN_POINTS)
                .map(u128::from)?;
            let pays_off = gain * 100_000 >= extra * UPGRADE_MIN_POINTS_PER_1000_REAIS;
            let keeps_everything = levels(&candidate.selection, usage)?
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
    let improved = levels(&candidate.selection, usage)?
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
