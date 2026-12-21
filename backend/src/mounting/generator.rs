//! Geração de montagens em duas etapas.
//!
//! A busca percorre até 50.000 combinações, mas uma resposta devolve no máximo 200. Por isso
//! [`search_at`] calcula só o necessário para classificar e ordenar, a partir de dados pré-calculados
//! por componente, e [`materialize`] monta a [`BuildConfig`] completa com as regras originais apenas
//! para o que será exposto. `tests/search_equivalence.rs` exige que as duas etapas concordem.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use super::build::{BuildConfig, Eligibility, GenerationResult, Rejection};
use super::ranking::RankKey;
use crate::catalog::Catalog;
use crate::compatibility::power::{
    PowerContribution, PsuWattage, classify_adequacy, evaluate_psu_adequacy, power_contribution,
    psu_wattage,
};
use crate::compatibility::rules::{
    check_case, check_cooler, check_cpu_motherboard, check_gpu, check_ram,
    cpu_has_integrated_graphics,
};
use crate::domain::compat::{CompatResult, RuleCheck};
use crate::domain::component::Component;
use crate::domain::enums::{
    CompatStatus, ComponentType, Currency, FinancialStatus, PriceFreshness, PsuAdequacy,
    RecommendationStatus,
};
use crate::domain::mount::MountRequest;
use crate::domain::power::{SAFETY_MARGIN_PERCENT, margin_watts};
use crate::domain::price::Money;
use crate::py::datetime::now_utc_micros;

pub const DEFAULT_MAX_COMBOS: u64 = 50_000;

const REQUIRED_ORDER: [ComponentType; 7] = [
    ComponentType::Cpu,
    ComponentType::Motherboard,
    ComponentType::Ram,
    ComponentType::Storage,
    ComponentType::Psu,
    ComponentType::Cooler,
    ComponentType::Case,
];

/// `must_use_existing` que o motor não pode honrar. Os índices são as posições na lista do pedido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MountOptionError {
    UnknownIds(Vec<(usize, String)>),
    DuplicateIds(Vec<(usize, String)>),
    /// Uma montagem tem uma peça por categoria.
    MoreThanOne {
        component_type: ComponentType,
        ids: Vec<String>,
    },
    /// O componente existe, mas a categoria não faz parte de uma montagem.
    NotABuildPart(String),
}

/// Resolve as peças fixadas, na ordem do pedido.
fn resolve_pins<'a>(
    catalog: &'a Catalog,
    ids: &[String],
) -> Result<Vec<&'a Component>, MountOptionError> {
    let mut pins: Vec<&'a Component> = Vec::with_capacity(ids.len());
    let mut unknown = Vec::new();
    let mut duplicates = Vec::new();
    let mut seen = HashSet::new();
    for (index, id) in ids.iter().enumerate() {
        match catalog.component_by_id(id) {
            None => unknown.push((index, id.clone())),
            Some(_) if !seen.insert(id) => duplicates.push((index, id.clone())),
            Some(component) => pins.push(component),
        }
    }
    if !unknown.is_empty() {
        return Err(MountOptionError::UnknownIds(unknown));
    }
    if !duplicates.is_empty() {
        return Err(MountOptionError::DuplicateIds(duplicates));
    }
    for pin in &pins {
        let component_type = pin.component_type;
        if component_type != ComponentType::Gpu && !REQUIRED_ORDER.contains(&component_type) {
            return Err(MountOptionError::NotABuildPart(pin.id.clone()));
        }
        let same: Vec<String> = pins
            .iter()
            .filter(|other| other.component_type == component_type)
            .map(|other| other.id.clone())
            .collect();
        if same.len() > 1 {
            return Err(MountOptionError::MoreThanOne {
                component_type,
                ids: same,
            });
        }
    }
    Ok(pins)
}

/// Os componentes de uma combinação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection<'a> {
    pub cpu: &'a Component,
    pub motherboard: &'a Component,
    pub ram: &'a Component,
    pub storage: &'a Component,
    pub gpu: Option<&'a Component>,
    pub cooler: &'a Component,
    pub case: &'a Component,
    pub psu: &'a Component,
}

/// Uma combinação avaliada, sem os textos e as listas de uma [`BuildConfig`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub id: String,
    pub selection: Selection<'a>,
    pub key: RankKey,
    pub compatibility: CompatStatus,
    pub psu_adequacy: PsuAdequacy,
    pub financial_status: FinancialStatus,
    pub recommendation_status: RecommendationStatus,
    pub total_cents: Option<u128>,
    pub unknown_checks: u8,
    pub has_stale_price: bool,
    pub has_incomparable_price: bool,
    pub has_spec_conflict: bool,
    pub has_out_of_stock: bool,
}

impl Candidate<'_> {
    /// Soma os códigos que `review_reasons` emitiria, sem formatar as mensagens.
    pub fn count_review_codes(&self, counts: &mut BTreeMap<&'static str, u64>) {
        let mut add = |code, amount| {
            if amount > 0 {
                *counts.entry(code).or_default() += amount;
            }
        };
        let before = (
            self.compatibility == CompatStatus::Unknown,
            self.psu_adequacy,
            self.financial_status,
        );
        if before.0 {
            add(
                "compatibility_unknown",
                u64::from(self.unknown_checks).max(1),
            );
        }
        match before.1 {
            PsuAdequacy::Unknown => add("psu_unknown", 1),
            PsuAdequacy::Insufficient => add("psu_insufficient", 1),
            PsuAdequacy::AdequateByModel | PsuAdequacy::Confirmed => {}
        }
        match before.2 {
            FinancialStatus::OverBudget => add("over_budget", 1),
            FinancialStatus::Indeterminate => add("cost_indeterminate", 1),
            FinancialStatus::WithinBudget => {}
        }
        add("stale_price", u64::from(self.has_stale_price));
        add("incomparable_price", u64::from(self.has_incomparable_price));
        add("spec_conflict", u64::from(self.has_spec_conflict));
        add("out_of_stock", u64::from(self.has_out_of_stock));
        let has_reason = before.0
            || before.1 == PsuAdequacy::Unknown
            || before.1 == PsuAdequacy::Insufficient
            || before.2 != FinancialStatus::WithinBudget
            || self.has_stale_price
            || self.has_incomparable_price
            || self.has_spec_conflict
            || self.has_out_of_stock;
        add("not_recommended", u64::from(!has_reason));
    }
}

/// Resultado da busca, já na ordem determinística.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search<'a> {
    pub candidates: Vec<Candidate<'a>>,
    pub rejected: Vec<Rejection>,
    pub limit_reached: bool,
}

/// Componente com tudo o que a busca consulta por combinação já resolvido.
#[derive(Clone, Copy)]
struct Part<'a> {
    component: &'a Component,
    watts: u64,
    power_missing: bool,
    cents: u64,
    price_missing: bool,
    stale: bool,
    incomparable: bool,
    conflict: bool,
    out_of_stock: bool,
    /// Algo na própria peça impede qualquer montagem com ela de ser recomendada.
    blocked: bool,
    /// A peça estava nas listas da passada anterior (ver [`passes`]).
    earlier: bool,
}

impl<'a> Part<'a> {
    fn new(catalog: &Catalog, component: &'a Component, currency: Currency, now: i64) -> Self {
        let (watts, power_missing) = match power_contribution(component) {
            PowerContribution::Published { watts, .. } | PowerContribution::Allowance { watts } => {
                (watts, false)
            }
            PowerContribution::Missing => (0, true),
        };
        let price = catalog.price_for(&component.id, currency);
        let stale = price.and_then(|price| catalog.price_freshness(price, now))
            == Some(PriceFreshness::Stale);
        let incomparable =
            price.is_none() && catalog.has_price_in_other_currency(&component.id, currency);
        let conflict = !component.spec_conflicts.is_empty();
        let out_of_stock = price.and_then(|price| price.in_stock) == Some(false);
        Self {
            component,
            watts,
            power_missing,
            cents: price.map_or(0, |price| price.price_cents),
            price_missing: price.is_none(),
            stale,
            incomparable,
            conflict,
            out_of_stock,
            blocked: price.is_none() || stale || incomparable || conflict || out_of_stock,
            earlier: false,
        }
    }

    /// Menor custo possível da peça. Preço ausente conta zero só aqui, como limite inferior da poda:
    /// o total da montagem continua desconhecido.
    const fn floor_cents(&self) -> u128 {
        if self.price_missing {
            0
        } else {
            self.cents as u128
        }
    }

    /// Ordem da busca, que não depende da ordem do JSON: peças com preço antes das sem preço, a mais
    /// barata antes, e o `id` (único no catálogo) desempata.
    fn search_order(&self, other: &Self) -> Ordering {
        (self.price_missing, self.cents, self.component.id.as_str()).cmp(&(
            other.price_missing,
            other.cents,
            other.component.id.as_str(),
        ))
    }
}

/// Sem iGPU comprovada, a GPU discreta é o único caminho de vídeo confirmado.
fn needs_gpu(cpu: &Part<'_>) -> bool {
    cpu_has_integrated_graphics(cpu.component).0 != Some(true)
}

fn parts_of<'a>(
    catalog: &'a Catalog,
    component_type: ComponentType,
    currency: Currency,
    now: i64,
) -> Vec<Part<'a>> {
    let mut parts: Vec<Part<'a>> = catalog
        .components_of_type(component_type)
        .map(|component| Part::new(catalog, component, currency, now))
        .collect();
    parts.sort_by(Part::search_order);
    parts
}

fn floor_of(parts: &[Part<'_>]) -> u128 {
    parts.iter().map(Part::floor_cents).min().unwrap_or(0)
}

/// As listas da busca, cada uma na ordem de [`Part::search_order`].
#[derive(Clone)]
struct Lists<'a> {
    cpus: Vec<Part<'a>>,
    motherboards: Vec<Part<'a>>,
    rams: Vec<Part<'a>>,
    storages: Vec<Part<'a>>,
    gpus: Vec<Part<'a>>,
    coolers: Vec<Part<'a>>,
    cases: Vec<Part<'a>>,
    psus: Vec<(Part<'a>, PsuWattage)>,
    /// A placa de vídeo foi fixada: entra na montagem mesmo com CPU que documenta iGPU.
    gpu_pinned: bool,
}

impl<'a> Lists<'a> {
    fn new(catalog: &'a Catalog, currency: Currency, now: i64) -> Self {
        let parts = |component_type| parts_of(catalog, component_type, currency, now);
        Self {
            cpus: parts(ComponentType::Cpu),
            motherboards: parts(ComponentType::Motherboard),
            rams: parts(ComponentType::Ram),
            storages: parts(ComponentType::Storage),
            gpus: parts(ComponentType::Gpu),
            coolers: parts(ComponentType::Cooler),
            cases: parts(ComponentType::Case),
            psus: parts(ComponentType::Psu)
                .into_iter()
                .map(|part| {
                    let wattage = psu_wattage(part.component);
                    (part, wattage)
                })
                .collect(),
            gpu_pinned: false,
        }
    }

    /// A categoria de cada peça fixada passa a ter só ela; as outras continuam inteiras.
    fn pin(&mut self, pins: &[&Component]) {
        for pin in pins {
            let list = match pin.component_type {
                ComponentType::Cpu => &mut self.cpus,
                ComponentType::Motherboard => &mut self.motherboards,
                ComponentType::Ram => &mut self.rams,
                ComponentType::Storage => &mut self.storages,
                ComponentType::Cooler => &mut self.coolers,
                ComponentType::Case => &mut self.cases,
                ComponentType::Gpu => {
                    self.gpu_pinned = true;
                    &mut self.gpus
                }
                ComponentType::Psu => {
                    self.psus.retain(|(part, _)| part.component.id == pin.id);
                    continue;
                }
                ComponentType::Other => continue,
            };
            list.retain(|part| part.component.id == pin.id);
        }
    }

    fn uses_gpu(&self, cpu: &Part<'_>) -> bool {
        self.gpu_pinned || needs_gpu(cpu)
    }

    /// Só as peças que não impedem a recomendação: com preço na moeda pedida, não `stale`, sem
    /// conflito de especificação e não indisponíveis quando observadas. `None` quando alguma
    /// categoria obrigatória fica vazia.
    fn recommendable(&self) -> Option<Self> {
        let keep = |parts: &[Part<'a>]| -> Vec<Part<'a>> {
            parts.iter().filter(|part| !part.blocked).copied().collect()
        };
        let lists = Self {
            cpus: keep(&self.cpus),
            motherboards: keep(&self.motherboards),
            rams: keep(&self.rams),
            storages: keep(&self.storages),
            gpus: keep(&self.gpus),
            coolers: keep(&self.coolers),
            cases: keep(&self.cases),
            psus: self
                .psus
                .iter()
                .filter(|(part, _)| !part.blocked)
                .copied()
                .collect(),
            gpu_pinned: self.gpu_pinned,
        };
        (!lists.required_empty()).then_some(lists)
    }

    fn required_empty(&self) -> bool {
        self.cpus.is_empty()
            || self.motherboards.is_empty()
            || self.rams.is_empty()
            || self.storages.is_empty()
            || self.coolers.is_empty()
            || self.cases.is_empty()
            || self.psus.is_empty()
            || (self.gpu_pinned && self.gpus.is_empty())
    }

    fn len(&self) -> usize {
        self.cpus.len()
            + self.motherboards.len()
            + self.rams.len()
            + self.storages.len()
            + self.gpus.len()
            + self.coolers.len()
            + self.cases.len()
            + self.psus.len()
    }

    /// Marca as peças que já estavam em `previous`; a passada só visita combinações com alguma peça
    /// nova.
    fn mark_earlier(&mut self, previous: &Self) {
        let seen: HashSet<*const Component> = [
            &previous.cpus,
            &previous.motherboards,
            &previous.rams,
            &previous.storages,
            &previous.gpus,
            &previous.coolers,
            &previous.cases,
        ]
        .into_iter()
        .flatten()
        .map(|part| std::ptr::from_ref(part.component))
        .chain(
            previous
                .psus
                .iter()
                .map(|(part, _)| std::ptr::from_ref(part.component)),
        )
        .collect();
        let mark = |part: &mut Part<'a>| {
            part.earlier = seen.contains(&std::ptr::from_ref(part.component));
        };
        for list in [
            &mut self.cpus,
            &mut self.motherboards,
            &mut self.rams,
            &mut self.storages,
            &mut self.gpus,
            &mut self.coolers,
            &mut self.cases,
        ] {
            list.iter_mut().for_each(mark);
        }
        self.psus.iter_mut().for_each(|(part, _)| mark(part));
    }

    /// Poda por orçamento antes do produto cartesiano: tira a peça que não cabe no orçamento nem
    /// com a opção mais barata de cada outra categoria. Nenhuma montagem dentro do orçamento perde
    /// peça aqui, porque cada uma das outras custa pelo menos o piso da sua categoria.
    ///
    /// CPU e GPU contam como um par: o piso do par soma a GPU mais barata só para CPU sem iGPU
    /// confirmada. `None` quando alguma categoria obrigatória fica vazia, isto é, nada cabe.
    fn within_budget(&self, budget_cents: u128) -> Option<Self> {
        let gpu_floor = floor_of(&self.gpus);
        let head_cost =
            |cpu: &Part<'_>| cpu.floor_cents() + if self.uses_gpu(cpu) { gpu_floor } else { 0 };
        let head_floor = self.cpus.iter().map(head_cost).min().unwrap_or(0);
        let psu_floor = self
            .psus
            .iter()
            .map(|(part, _)| part.floor_cents())
            .min()
            .unwrap_or(0);
        let floors = [
            floor_of(&self.motherboards),
            floor_of(&self.rams),
            floor_of(&self.storages),
            floor_of(&self.coolers),
            floor_of(&self.cases),
        ];
        let base = head_floor + psu_floor + floors.iter().sum::<u128>();
        let fits = |own_cost: u128, own_floor: u128| base - own_floor + own_cost <= budget_cents;
        let keep = |parts: &[Part<'a>], own_floor: u128| -> Vec<Part<'a>> {
            parts
                .iter()
                .filter(|part| fits(part.floor_cents(), own_floor))
                .copied()
                .collect()
        };
        // A GPU só serve a CPUs sem iGPU; o par mais barato com ela usa a mais barata delas.
        let gpu_cpu_floor = self
            .cpus
            .iter()
            .filter(|cpu| self.uses_gpu(cpu))
            .map(Part::floor_cents)
            .min();
        let pruned = Self {
            cpus: self
                .cpus
                .iter()
                .filter(|cpu| fits(head_cost(cpu), head_floor))
                .copied()
                .collect(),
            gpus: gpu_cpu_floor.map_or_else(Vec::new, |cpu_floor| {
                self.gpus
                    .iter()
                    .filter(|gpu| fits(cpu_floor + gpu.floor_cents(), head_floor))
                    .copied()
                    .collect()
            }),
            motherboards: keep(&self.motherboards, floors[0]),
            rams: keep(&self.rams, floors[1]),
            storages: keep(&self.storages, floors[2]),
            coolers: keep(&self.coolers, floors[3]),
            cases: keep(&self.cases, floors[4]),
            psus: self
                .psus
                .iter()
                .filter(|(part, _)| fits(part.floor_cents(), psu_floor))
                .copied()
                .collect(),
            gpu_pinned: self.gpu_pinned,
        };
        (!pruned.required_empty()).then_some(pruned)
    }

    /// Limite superior de combinações, para reservar a lista de candidatos de uma vez.
    fn upper_bound(&self) -> u64 {
        let gpu_factor = self.gpus.len().max(1);
        [
            self.cpus.len(),
            gpu_factor,
            self.motherboards.len(),
            self.rams.len(),
            self.storages.len(),
            self.coolers.len(),
            self.cases.len(),
            self.psus.len(),
        ]
        .iter()
        .fold(1_u64, |product, &size| product.saturating_mul(size as u64))
    }
}

fn financial_status(total_cents: Option<u128>, budget_cents: u128) -> FinancialStatus {
    match total_cents {
        None => FinancialStatus::Indeterminate,
        Some(total) if total > budget_cents => FinancialStatus::OverBudget,
        Some(_) => FinancialStatus::WithinBudget,
    }
}

fn incompatible(detail: &'static str) -> Rejection {
    Rejection {
        reason: "incompatible",
        detail: Cow::Borrowed(detail),
    }
}

/// Busca com o relógio atual.
pub fn search<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    max_combos: u64,
) -> Result<Search<'a>, MountOptionError> {
    search_at(catalog, request, max_combos, now_utc_micros())
}

/// Produto cartesiano com poda; `max_combos == 0` significa ilimitado. Cada combinação incompatível
/// gera uma rejeição, inclusive repetida: as contagens aparecem em `NO_CONFIG_MATCH`.
///
/// As peças de `must_use_existing` são as únicas candidatas da sua categoria, então estão em toda
/// montagem; o resto é completado com as mesmas regras.
///
/// O resultado não depende da ordem do catálogo:
///
/// 1. cada lista é ordenada por preço e `id` (`Part::search_order`);
/// 2. a poda por orçamento (`Lists::within_budget`) tira, antes do produto, as peças que não cabem
///    em nenhuma montagem dentro do orçamento;
/// 3. as passadas (`passes`) gastam o limite primeiro nas peças recomendáveis que cabem, depois em todas as
///    que cabem e por fim em todas, para explicar em `review_candidates` o que não foi recomendado;
/// 4. em cada passada o limite é dividido entre as CPUs, e o de cada CPU entre as suas GPUs, com o
///    que sobra de um ramo passando aos seguintes: toda CPU e toda GPU compatível entram na busca, e
///    dentro de cada ramo as combinações mais baratas vêm primeiro.
///
/// As regras são funções puras dos componentes, então cada par é avaliado uma vez; a rejeição
/// continua sendo registrada por ocorrência.
pub fn search_at<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    max_combos: u64,
    now_utc_micros: i64,
) -> Result<Search<'a>, MountOptionError> {
    let pins = resolve_pins(catalog, &request.must_use_existing)?;
    for required in REQUIRED_ORDER {
        if catalog.components_of_type(required).next().is_none() {
            return Ok(Search {
                rejected: vec![Rejection {
                    reason: "missing_required",
                    detail: Cow::Borrowed(required.as_str()),
                }],
                ..Search::default()
            });
        }
    }

    let mut lists = Lists::new(catalog, request.currency, now_utc_micros);
    lists.pin(&pins);
    Ok(Walk::run(
        passes(lists, request.budget_cents),
        request.budget_cents,
        max_combos,
    ))
}

/// Passadas da busca, da mais relevante para a menos relevante:
///
/// 1. peças que não impedem a recomendação e cabem no orçamento;
/// 2. todas as peças que cabem no orçamento;
/// 3. todas as peças.
///
/// Cada passada contém a anterior e só visita combinações com alguma peça nova; passadas iguais à
/// anterior são omitidas. Todas dividem o mesmo limite, então ele é gasto primeiro no que pode ser
/// recomendado, e o que sobra explica em `review_candidates` o que não pôde.
fn passes(all: Lists<'_>, budget_cents: u128) -> Vec<Lists<'_>> {
    let candidates = [
        all.recommendable()
            .and_then(|lists| lists.within_budget(budget_cents)),
        all.within_budget(budget_cents),
    ];
    let mut passes: Vec<Lists<'_>> = Vec::with_capacity(3);
    for mut lists in candidates.into_iter().flatten().chain([all]) {
        if let Some(previous) = passes.last() {
            if previous.len() == lists.len() {
                continue;
            }
            lists.mark_earlier(previous);
        }
        passes.push(lists);
    }
    passes
}

/// Parte justa do limite restante para o próximo de `left` ramos (`None` é ilimitado). O que um
/// ramo não usa passa para os seguintes.
fn share(remaining: Option<u64>, left: usize) -> Option<u64> {
    remaining.map(|remaining| remaining.div_ceil(left.max(1) as u64))
}

/// Percurso das passadas, acumulando candidatos e rejeições.
///
/// Uma rejeição é registrada uma vez por ocorrência no produto completo: um trecho de combinação
/// cujas peças todas já estavam na passada anterior foi registrado lá.
struct Walk<'a> {
    budget_cents: u128,
    candidates: Vec<Candidate<'a>>,
    rejected: Vec<Rejection>,
    limit_reached: bool,
}

/// Verificações de pares, calculadas uma vez por passada.
struct Checks {
    ram: Vec<Vec<CompatResult>>,
    case: Vec<Vec<CompatResult>>,
    gpu: Vec<CompatResult>,
}

impl<'a> Walk<'a> {
    fn run(passes: Vec<Lists<'a>>, budget_cents: u128, max_combos: u64) -> Search<'a> {
        // O produto das listas limita o total, e o limite de combinações o corta; reservar evita
        // realocar e copiar a lista enquanto ela cresce.
        let upper_bound = passes.last().map_or(0, Lists::upper_bound);
        let capacity = upper_bound.min(if max_combos > 0 {
            max_combos
        } else {
            DEFAULT_MAX_COMBOS
        });
        let mut walk = Walk {
            budget_cents,
            candidates: Vec::with_capacity(usize::try_from(capacity).unwrap_or(0)),
            rejected: Vec::new(),
            limit_reached: false,
        };
        let mut remaining = (max_combos > 0).then_some(max_combos);
        for lists in &passes {
            if walk.exhausted(remaining) {
                break;
            }
            let used = walk.pass(lists, remaining);
            remaining = remaining.map(|remaining| remaining - used);
        }

        let mut candidates = walk.candidates;
        candidates.sort_unstable_by(|left, right| {
            left.key
                .cmp(&right.key)
                .then_with(|| left.id.cmp(&right.id))
        });
        Search {
            candidates,
            rejected: walk.rejected,
            limit_reached: walk.limit_reached,
        }
    }

    /// O limite acabou e já se sabe que algo ficou de fora: os ramos seguintes não precisam rodar.
    /// Com o limite zerado e nada cortado ainda, o próximo ramo roda com cota zero só para descobrir
    /// se tinha alguma combinação.
    const fn exhausted(&self, remaining: Option<u64>) -> bool {
        matches!(remaining, Some(0)) && self.limit_reached
    }

    /// Uma passada com o limite restante. As CPUs recebem partes justas em ordem crescente do
    /// tamanho do seu ramo, para que o que um ramo pequeno não usa vá para os grandes.
    fn pass(&mut self, lists: &Lists<'a>, quota: Option<u64>) -> u64 {
        let checks = Checks {
            ram: lists
                .motherboards
                .iter()
                .map(|board| {
                    lists
                        .rams
                        .iter()
                        .map(|ram| check_ram(Some(board.component), &[ram.component]))
                        .collect()
                })
                .collect(),
            case: lists
                .motherboards
                .iter()
                .map(|board| {
                    lists
                        .cases
                        .iter()
                        .map(|case| check_case(Some(board.component), Some(case.component)))
                        .collect()
                })
                .collect(),
            gpu: lists
                .gpus
                .iter()
                .map(|gpu| check_gpu(Some(gpu.component)))
                .collect(),
        };
        let mut order: Vec<(u64, &Part<'a>)> = lists
            .cpus
            .iter()
            .map(|cpu| (branch_size(lists, &checks, cpu), cpu))
            .collect();
        order.sort_by_key(|&(size, _)| size);

        let (mut remaining, mut used) = (quota, 0);
        for (index, &(_, cpu)) in order.iter().enumerate() {
            if self.exhausted(remaining) {
                break;
            }
            let spent = self.cpu(lists, &checks, cpu, share(remaining, order.len() - index));
            used += spent;
            remaining = remaining.map(|remaining| remaining - spent);
        }
        used
    }

    /// Percorre uma CPU com a cota dada e devolve quantas combinações usou.
    fn cpu(
        &mut self,
        lists: &Lists<'a>,
        checks: &Checks,
        cpu: &Part<'a>,
        quota: Option<u64>,
    ) -> u64 {
        if !lists.uses_gpu(cpu) {
            // A CPU documenta gráficos integrados: nenhuma placa é exigida nem somada ao preço.
            return self.builds(lists, checks, cpu, None, quota);
        }
        if lists.gpus.is_empty() {
            if !cpu.earlier {
                self.rejected.push(Rejection {
                    reason: "missing_required",
                    detail: Cow::Borrowed("gpu"),
                });
            }
            return 0;
        }
        let mut viable = Vec::with_capacity(lists.gpus.len());
        for (gpu, check) in lists.gpus.iter().zip(&checks.gpu) {
            if check.status == CompatStatus::Incompatible {
                if !(cpu.earlier && gpu.earlier) {
                    self.rejected.push(incompatible(check.reason));
                }
            } else {
                viable.push((gpu, check.status));
            }
        }
        let (mut remaining, mut used) = (quota, 0);
        for (index, &(gpu, status)) in viable.iter().enumerate() {
            if self.exhausted(remaining) {
                break;
            }
            let share = share(remaining, viable.len() - index);
            let spent = self.builds(lists, checks, cpu, Some((gpu, status)), share);
            used += spent;
            remaining = remaining.map(|remaining| remaining - spent);
        }
        used
    }

    /// Percorre as montagens de uma CPU e GPU na ordem das listas (as mais baratas primeiro) até a
    /// cota. Devolve quantas combinações usou.
    fn builds(
        &mut self,
        lists: &Lists<'a>,
        checks: &Checks,
        cpu: &Part<'a>,
        gpu: Option<(&Part<'a>, CompatStatus)>,
        quota: Option<u64>,
    ) -> u64 {
        let gpu_check = gpu.map(|(_, status)| status);
        let gpu = gpu.map(|(part, _)| part);
        let head_old = cpu.earlier && gpu.is_none_or(|gpu| gpu.earlier);
        let cooler_checks: Vec<CompatResult> = lists
            .coolers
            .iter()
            .map(|cooler| check_cooler(Some(cpu.component), Some(cooler.component)))
            .collect();
        let mut used: u64 = 0;

        for (board_index, board) in lists.motherboards.iter().enumerate() {
            let board_old = head_old && board.earlier;
            let cpu_board = check_cpu_motherboard(Some(cpu.component), Some(board.component));
            if cpu_board.status == CompatStatus::Incompatible {
                if !board_old {
                    self.rejected.push(incompatible(cpu_board.reason));
                }
                continue;
            }
            for (ram, ram_check) in lists.rams.iter().zip(&checks.ram[board_index]) {
                let ram_old = board_old && ram.earlier;
                if ram_check.status == CompatStatus::Incompatible {
                    if !ram_old {
                        self.rejected.push(incompatible(ram_check.reason));
                    }
                    continue;
                }
                for storage in &lists.storages {
                    let storage_old = ram_old && storage.earlier;
                    for (cooler, cooler_check) in lists.coolers.iter().zip(&cooler_checks) {
                        let cooler_old = storage_old && cooler.earlier;
                        if cooler_check.status == CompatStatus::Incompatible {
                            if !cooler_old {
                                self.rejected.push(incompatible(cooler_check.reason));
                            }
                            continue;
                        }
                        for (case, case_check) in lists.cases.iter().zip(&checks.case[board_index])
                        {
                            let case_old = cooler_old && case.earlier;
                            if case_check.status == CompatStatus::Incompatible {
                                if !case_old {
                                    self.rejected.push(incompatible(case_check.reason));
                                }
                                continue;
                            }

                            let load = [cpu, board, ram, storage, cooler, case]
                                .into_iter()
                                .chain(gpu);
                            let mut subtotal: u128 = 0;
                            let mut power_missing = false;
                            for part in load {
                                subtotal += u128::from(part.watts);
                                power_missing |= part.power_missing;
                            }
                            let required = subtotal + margin_watts(subtotal, SAFETY_MARGIN_PERCENT);

                            let statuses = [
                                Some(cpu_board.status),
                                Some(ram_check.status),
                                Some(cooler_check.status),
                                Some(case_check.status),
                                gpu_check,
                            ];
                            let unknown_checks = statuses
                                .iter()
                                .filter(|status| **status == Some(CompatStatus::Unknown))
                                .count() as u8;
                            let compatibility = if unknown_checks > 0 {
                                CompatStatus::Unknown
                            } else {
                                CompatStatus::Confirmed
                            };

                            for (psu, wattage) in &lists.psus {
                                if case_old && psu.earlier {
                                    // Visitada na passada anterior.
                                    continue;
                                }
                                if quota.is_some_and(|quota| used >= quota) {
                                    self.limit_reached = true;
                                    return used;
                                }
                                used += 1;
                                let selection = Selection {
                                    cpu: cpu.component,
                                    motherboard: board.component,
                                    ram: ram.component,
                                    storage: storage.component,
                                    gpu: gpu.map(|part| part.component),
                                    cooler: cooler.component,
                                    case: case.component,
                                    psu: psu.component,
                                };
                                let psu_adequacy =
                                    classify_adequacy(*wattage, required, power_missing);
                                if psu_adequacy == PsuAdequacy::Insufficient {
                                    // O texto só é montado no caminho raro em que será usado.
                                    let powered = powered_components(&selection);
                                    self.rejected.push(Rejection {
                                        reason: "psu_insufficient",
                                        detail: Cow::Owned(
                                            evaluate_psu_adequacy(Some(psu.component), &powered)
                                                .reason,
                                        ),
                                    });
                                    continue;
                                }

                                let mut known_cents: u128 = 0;
                                let mut price_missing = false;
                                let mut has_stale_price = false;
                                let mut has_incomparable_price = false;
                                let mut has_spec_conflict = false;
                                let mut has_out_of_stock = false;
                                for part in [cpu, board, ram, storage, cooler, case, psu]
                                    .into_iter()
                                    .chain(gpu)
                                {
                                    known_cents += u128::from(part.cents);
                                    price_missing |= part.price_missing;
                                    has_stale_price |= part.stale;
                                    has_incomparable_price |= part.incomparable;
                                    has_spec_conflict |= part.conflict;
                                    has_out_of_stock |= part.out_of_stock;
                                }
                                let total_cents = (!price_missing).then_some(known_cents);
                                let financial = financial_status(total_cents, self.budget_cents);
                                let recommendation_status = Eligibility {
                                    compatibility,
                                    psu_adequacy,
                                    total_known: total_cents.is_some(),
                                    financial_status: financial,
                                    has_missing_price: price_missing,
                                    has_stale_price,
                                    has_incomparable_price,
                                    has_spec_conflict,
                                    has_out_of_stock,
                                }
                                .recommendation_status();

                                self.candidates.push(Candidate {
                                    id: build_id(&selection),
                                    selection,
                                    key: RankKey::new(
                                        recommendation_status,
                                        compatibility,
                                        psu_adequacy,
                                        financial,
                                        total_cents,
                                    ),
                                    compatibility,
                                    psu_adequacy,
                                    financial_status: financial,
                                    recommendation_status,
                                    total_cents,
                                    unknown_checks,
                                    has_stale_price,
                                    has_incomparable_price,
                                    has_spec_conflict,
                                    has_out_of_stock,
                                });
                            }
                        }
                    }
                }
            }
        }
        used
    }
}

/// Limite superior das combinações de uma CPU nas listas dadas, contando só pares compatíveis.
fn branch_size(lists: &Lists<'_>, checks: &Checks, cpu: &Part<'_>) -> u64 {
    let compatible = |results: &[CompatResult]| {
        results
            .iter()
            .filter(|result| result.status != CompatStatus::Incompatible)
            .count() as u64
    };
    let gpus = if lists.uses_gpu(cpu) {
        compatible(&checks.gpu)
    } else {
        1
    };
    let coolers = lists
        .coolers
        .iter()
        .filter(|cooler| {
            check_cooler(Some(cpu.component), Some(cooler.component)).status
                != CompatStatus::Incompatible
        })
        .count() as u64;
    let boards: u64 = lists
        .motherboards
        .iter()
        .enumerate()
        .filter(|(_, board)| {
            check_cpu_motherboard(Some(cpu.component), Some(board.component)).status
                != CompatStatus::Incompatible
        })
        .map(|(index, _)| compatible(&checks.ram[index]) * compatible(&checks.case[index]))
        .sum();
    gpus * boards * lists.storages.len() as u64 * coolers * lists.psus.len() as u64
}

fn selected_components<'a>(selection: &Selection<'a>) -> Vec<&'a Component> {
    let mut selected = vec![
        selection.cpu,
        selection.motherboard,
        selection.ram,
        selection.storage,
    ];
    selected.extend(selection.gpu);
    selected.extend([selection.cooler, selection.case, selection.psu]);
    selected
}

fn powered_components<'a>(selection: &Selection<'a>) -> Vec<&'a Component> {
    let mut powered = vec![
        selection.cpu,
        selection.motherboard,
        selection.ram,
        selection.storage,
    ];
    powered.extend(selection.gpu);
    powered.extend([selection.cooler, selection.case]);
    powered
}

/// IDs de todos os componentes, na ordem CPU, placa-mãe, RAM, armazenamento, GPU, cooler, gabinete e
/// fonte.
fn build_id(selection: &Selection<'_>) -> String {
    let parts = [
        Some(selection.cpu),
        Some(selection.motherboard),
        Some(selection.ram),
        Some(selection.storage),
        selection.gpu,
        Some(selection.cooler),
        Some(selection.case),
        Some(selection.psu),
    ];
    let mut id = String::with_capacity(parts.iter().flatten().map(|part| part.id.len() + 1).sum());
    for part in parts.iter().flatten() {
        if !id.is_empty() {
            id.push('|');
        }
        id.push_str(&part.id);
    }
    id
}

struct Costs<'a> {
    total: Option<Money>,
    known_subtotal: Money,
    missing: Vec<&'a str>,
    stale: Vec<&'a str>,
    aging: Vec<&'a str>,
    freshness: Option<PriceFreshness>,
    oldest_observed_at: Option<&'a str>,
    incomparable: Vec<&'a str>,
    out_of_stock: Vec<&'a str>,
}

/// O subtotal conhecido inclui só preços na moeda pedida. Preço ausente nunca vale zero no total, e
/// preços em outras moedas não contam, não são convertidos e aparecem em `incomparable`.
fn calculate_costs<'a>(
    catalog: &'a Catalog,
    components: &[&'a Component],
    currency: Currency,
    now_utc_micros: i64,
) -> Costs<'a> {
    let mut subtotal = Money::new(0, currency);
    let mut missing = Vec::new();
    let mut stale = Vec::new();
    let mut aging = Vec::new();
    let mut freshness: Option<PriceFreshness> = None;
    let mut oldest: Option<(i64, &'a str)> = None;
    let mut incomparable = Vec::new();
    let mut out_of_stock = Vec::new();

    for component in components {
        let Some(price) = catalog.price_for(&component.id, currency) else {
            missing.push(component.id.as_str());
            if catalog.has_price_in_other_currency(&component.id, currency) {
                incomparable.push(component.id.as_str());
            }
            continue;
        };
        subtotal = subtotal
            .checked_add(Money::new(u128::from(price.price_cents), currency))
            .expect("o preço selecionado está na moeda do subtotal");
        if price.in_stock == Some(false) {
            out_of_stock.push(component.id.as_str());
        }
        let state = catalog.price_freshness(price, now_utc_micros);
        match state {
            Some(PriceFreshness::Stale) => stale.push(component.id.as_str()),
            Some(PriceFreshness::Aging) => aging.push(component.id.as_str()),
            Some(PriceFreshness::Fresh) | None => {}
        }
        freshness = freshness.max(state);
        if let Some(observed) = price.observed_utc_micros()
            && oldest.is_none_or(|(current, _)| observed < current)
        {
            oldest = Some((observed, price.last_updated_iso8601.as_str()));
        }
    }

    Costs {
        total: missing.is_empty().then_some(subtotal),
        known_subtotal: subtotal,
        missing,
        stale,
        aging,
        freshness,
        oldest_observed_at: oldest.map(|(_, text)| text),
        incomparable,
        out_of_stock,
    }
}

/// Monta a configuração completa de um candidato com as regras originais.
pub fn materialize<'a>(
    catalog: &'a Catalog,
    candidate: &Candidate<'a>,
    request: &MountRequest,
    now_utc_micros: i64,
) -> BuildConfig<'a> {
    let selection = &candidate.selection;
    let psu_assessment = evaluate_psu_adequacy(Some(selection.psu), &powered_components(selection));

    let mut checks = vec![
        RuleCheck::from_compat(
            "cpu_motherboard",
            check_cpu_motherboard(Some(selection.cpu), Some(selection.motherboard)),
        ),
        RuleCheck::from_compat(
            "ram",
            check_ram(Some(selection.motherboard), &[selection.ram]),
        ),
        RuleCheck::from_compat(
            "cooler",
            check_cooler(Some(selection.cpu), Some(selection.cooler)),
        ),
        RuleCheck::from_compat(
            "case",
            check_case(Some(selection.motherboard), Some(selection.case)),
        ),
    ];
    if selection.gpu.is_some() {
        checks.push(RuleCheck::from_compat("gpu", check_gpu(selection.gpu)));
    }
    let is_unknown = |check: &&RuleCheck| check.status == CompatStatus::Unknown;
    let compatibility = if checks.iter().any(|check| is_unknown(&check)) {
        CompatStatus::Unknown
    } else {
        CompatStatus::Confirmed
    };
    let compatibility_notes = checks
        .iter()
        .filter(is_unknown)
        .map(|check| check.reason)
        .collect();

    let selected = selected_components(selection);
    let costs = calculate_costs(catalog, &selected, request.currency, now_utc_micros);
    let financial = financial_status(
        costs.total.map(|total| total.amount_cents),
        request.budget_cents,
    );
    let spec_conflict_component_ids: Vec<&'a str> = selected
        .iter()
        .filter(|component| !component.spec_conflicts.is_empty())
        .map(|component| component.id.as_str())
        .collect();
    let recommendation_status = Eligibility {
        compatibility,
        psu_adequacy: psu_assessment.adequacy,
        total_known: costs.total.is_some(),
        financial_status: financial,
        has_missing_price: !costs.missing.is_empty(),
        has_stale_price: !costs.stale.is_empty(),
        has_incomparable_price: !costs.incomparable.is_empty(),
        has_spec_conflict: !spec_conflict_component_ids.is_empty(),
        has_out_of_stock: !costs.out_of_stock.is_empty(),
    }
    .recommendation_status();

    BuildConfig {
        id: candidate.id.clone(),
        cpu: selection.cpu,
        motherboard: selection.motherboard,
        ram: vec![selection.ram],
        storage: vec![selection.storage],
        gpu: selection.gpu,
        psu: selection.psu,
        cooler: selection.cooler,
        case: selection.case,
        compatibility,
        compatibility_notes,
        total: costs.total,
        currency: request.currency,
        financial_status: financial,
        psu_assessment,
        checks,
        known_subtotal: costs.known_subtotal,
        missing_price_component_ids: costs.missing,
        stale_price_component_ids: costs.stale,
        aging_price_component_ids: costs.aging,
        price_freshness: costs.freshness,
        oldest_price_observed_at: costs.oldest_observed_at,
        incomparable_price_component_ids: costs.incomparable,
        spec_conflict_component_ids,
        out_of_stock_component_ids: costs.out_of_stock,
        recommendation_status,
    }
}

/// Todas as montagens materializadas, usando o relógio atual.
pub fn generate<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    max_combos: u64,
) -> Result<GenerationResult<'a>, MountOptionError> {
    generate_at(catalog, request, max_combos, now_utc_micros())
}

/// Todas as montagens materializadas. O caminho HTTP usa [`search_at`] e materializa só a página.
pub fn generate_at<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    max_combos: u64,
    now_utc_micros: i64,
) -> Result<GenerationResult<'a>, MountOptionError> {
    let found = search_at(catalog, request, max_combos, now_utc_micros)?;
    Ok(GenerationResult {
        configs: found
            .candidates
            .iter()
            .map(|candidate| materialize(catalog, candidate, request, now_utc_micros))
            .collect(),
        rejected: found.rejected,
        limit_reached: found.limit_reached,
    })
}
