//! Geração de montagens em duas etapas.
//!
//! A busca percorre até 50.000 combinações, mas uma resposta devolve no máximo 200. Por isso
//! [`search_at`] calcula só o necessário para classificar e ordenar, a partir de dados pré-calculados
//! por componente, e [`materialize`] monta a [`BuildConfig`] completa com as regras originais apenas
//! para o que será exposto. `tests/search_equivalence.rs` exige que as duas etapas concordem.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use super::build::{BuildConfig, Eligibility, GenerationResult, KitPurchase, Rejection};
use super::picks::outpaced;
use super::ranking::RankKey;
use crate::catalog::Catalog;
use crate::compatibility::power::{
    PowerContribution, PsuWattage, classify_adequacy, evaluate_psu_adequacy, power_contribution,
    psu_wattage, recommended_psu_watts,
};
use crate::compatibility::rules::{
    GpuCaseFit, check_case, check_cooler, check_cooler_case, check_cpu_motherboard, check_gpu,
    check_included_cooler, check_included_cooler_case, check_ram, cpu_has_integrated_graphics,
    gpu_case_fit,
};
use crate::domain::compat::{CompatResult, RuleCheck};
use crate::domain::component::{Component, UnverifiedGpuLength};
use crate::domain::enums::{
    BuildStatus, CompatStatus, ComponentType, Currency, FinancialStatus, PriceFreshness,
    PsuAdequacy, RecommendationStatus,
};
use crate::domain::kit::Kit;
use crate::domain::mount::{Buying, MountRequest};
use crate::domain::power::{SAFETY_MARGIN_PERCENT, category_allowance_watts, margin_watts};
use crate::domain::price::Money;
use crate::py::datetime::now_utc_micros;

pub const DEFAULT_MAX_COMBOS: u64 = 50_000;

/// Quantas vezes o limite vale para as montagens confirmadas (as duas primeiras passagens). Elas são o
/// produto; as por confirmar só preenchem a revisão, e são as primeiras a ficar de fora.
pub const CONFIRMED_LIMIT_FACTOR: u64 = 8;

const REQUIRED_ORDER: [ComponentType; 7] = [
    ComponentType::Cpu,
    ComponentType::Motherboard,
    ComponentType::Ram,
    ComponentType::Storage,
    ComponentType::Psu,
    ComponentType::Cooler,
    ComponentType::Case,
];

/// Peças fixadas (`must_use` ou já tenho) que o motor não pode honrar. Os índices são as posições
/// na lista do pedido de cada variante.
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
    /// As mesmas validações de `must_use_existing`, para `owned_component_ids`.
    OwnedUnknownIds(Vec<(usize, String)>),
    OwnedDuplicateIds(Vec<(usize, String)>),
    OwnedMoreThanOne {
        component_type: ComponentType,
        ids: Vec<String>,
    },
    OwnedNotABuildPart(String),
    /// O mesmo ID nas duas listas fixadas; o índice é o da lista de peças já tenho.
    InBothLists(Vec<(usize, String)>),
    /// Categorias repetidas entre as duas listas, com IDs diferentes (`must`, depois já tenho).
    ConflictingPins {
        component_type: ComponentType,
        ids: Vec<String>,
    },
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

/// Resolve as duas listas fixadas. Além das validações de cada uma, um ID não pode estar nas duas
/// listas, e as duas juntas respeitam uma peça por categoria.
fn resolve_fixated<'a>(
    catalog: &'a Catalog,
    must_use_existing: &[String],
    owned_component_ids: &[String],
) -> Result<(Vec<&'a Component>, Vec<&'a Component>), MountOptionError> {
    let must = resolve_pins(catalog, must_use_existing)?;
    let owned = resolve_pins(catalog, owned_component_ids).map_err(|error| match error {
        MountOptionError::UnknownIds(unknown) => MountOptionError::OwnedUnknownIds(unknown),
        MountOptionError::DuplicateIds(duplicates) => {
            MountOptionError::OwnedDuplicateIds(duplicates)
        }
        MountOptionError::MoreThanOne {
            component_type,
            ids,
        } => MountOptionError::OwnedMoreThanOne {
            component_type,
            ids,
        },
        MountOptionError::NotABuildPart(id) => MountOptionError::OwnedNotABuildPart(id),
        other => other,
    })?;
    let both: Vec<(usize, String)> = owned_component_ids
        .iter()
        .enumerate()
        .filter(|(_, id)| must_use_existing.iter().any(|must_id| must_id == *id))
        .map(|(index, id)| (index, id.clone()))
        .collect();
    if !both.is_empty() {
        return Err(MountOptionError::InBothLists(both));
    }
    for owned_pin in &owned {
        if let Some(must_pin) = must
            .iter()
            .find(|pin| pin.component_type == owned_pin.component_type)
        {
            return Err(MountOptionError::ConflictingPins {
                component_type: owned_pin.component_type,
                ids: vec![must_pin.id.clone(), owned_pin.id.clone()],
            });
        }
    }
    Ok((must, owned))
}

/// Os componentes de uma combinação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection<'a> {
    pub cpu: &'a Component,
    pub motherboard: &'a Component,
    pub ram: &'a Component,
    pub storage: &'a Component,
    pub gpu: Option<&'a Component>,
    /// `None` quando vale o cooler que vem na caixa do processador.
    pub cooler: Option<&'a Component>,
    pub case: &'a Component,
    pub psu: &'a Component,
}

/// Uma combinação avaliada, sem os textos e as listas de uma [`BuildConfig`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub id: String,
    pub selection: Selection<'a>,
    /// O kit que traz parte das peças, quando ele sai mais barato que comprá-las avulsas.
    pub kit: Option<&'a Kit>,
    pub key: RankKey,
    pub compatibility: CompatStatus,
    /// Nada por confirmar, ou só o que os avisos do kit cobrem.
    pub settled: bool,
    pub psu_adequacy: PsuAdequacy,
    pub financial_status: FinancialStatus,
    pub recommendation_status: RecommendationStatus,
    pub total_cents: Option<u128>,
    pub unknown_checks: u8,
    pub has_stale_price: bool,
    pub has_unavailable_offer: bool,
    pub has_unknown_availability: bool,
    pub has_incomparable_price: bool,
    pub has_spec_conflict: bool,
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
        add("unavailable_offer", u64::from(self.has_unavailable_offer));
        add(
            "availability_unknown",
            u64::from(self.has_unknown_availability),
        );
        add("incomparable_price", u64::from(self.has_incomparable_price));
        add("spec_conflict", u64::from(self.has_spec_conflict));
        let has_reason = before.0
            || before.1 == PsuAdequacy::Unknown
            || before.1 == PsuAdequacy::Insufficient
            || before.2 != FinancialStatus::WithinBudget
            || self.has_stale_price
            || self.has_unavailable_offer
            || self.has_unknown_availability
            || self.has_incomparable_price
            || self.has_spec_conflict;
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
struct Part<'a> {
    component: &'a Component,
    watts: u64,
    power_missing: bool,
    /// Só em placa de vídeo com a recomendação publicada.
    recommended_psu_watts: Option<u64>,
    cents: u64,
    price_missing: bool,
    stale: bool,
    unavailable: bool,
    availability_unknown: bool,
    incomparable: bool,
    conflict: bool,
    /// Preço atual na moeda pedida, estoque confirmado e nenhum conflito de especificação: a peça
    /// pode compor uma recomendação. Compatibilidade, fonte e orçamento dependem da combinação.
    recommendable: bool,
    /// Sem oferta avulsa: só entra na montagem pelo kit que a traz.
    only_in_kit: bool,
}

impl<'a> Part<'a> {
    fn new(
        catalog: &Catalog,
        component: &'a Component,
        // De quem é a oferta: a própria peça ou o kit que a traz.
        offer_of: &str,
        currency: Currency,
        now: i64,
        owned: bool,
        buying: Buying,
    ) -> Self {
        let (watts, power_missing) = match power_contribution(component) {
            PowerContribution::Published { watts, .. } | PowerContribution::Allowance { watts } => {
                (watts, false)
            }
            PowerContribution::Missing => (0, true),
        };
        let price = catalog.offer_for(offer_of, currency, buying, now);
        let stale = price.and_then(|price| catalog.price_freshness(price, now))
            == Some(PriceFreshness::Stale);
        let unavailable = price.is_some_and(|price| price.in_stock == Some(false));
        let availability_unknown = price.is_some_and(|price| price.in_stock.is_none());
        let conflict = !component.spec_conflicts.is_empty();
        Self {
            component,
            watts,
            power_missing,
            recommended_psu_watts: recommended_psu_watts(component),
            // Peça que a pessoa já tem custa zero e o preço dela não entra em nenhum critério:
            // sem preço, vencido ou sem estoque não impede a recomendação. O conflito de ficha
            // continua valendo, então segue fora das recomendáveis.
            cents: if owned {
                0
            } else {
                price.map_or(0, |price| price.cents_when(buying.pay_with_pix))
            },
            price_missing: !owned && price.is_none(),
            stale: !owned && stale,
            unavailable: !owned && unavailable,
            availability_unknown: !owned && availability_unknown,
            incomparable: !owned
                && price.is_none()
                && catalog.has_price_in_other_currency(offer_of, currency),
            conflict,
            only_in_kit: false,
            recommendable: if owned {
                !conflict
            } else {
                price.is_some() && !stale && !unavailable && !availability_unknown && !conflict
            },
        }
    }
}

fn parts_of<'a>(
    catalog: &'a Catalog,
    component_type: ComponentType,
    currency: Currency,
    now: i64,
    owned_ids: &HashSet<&str>,
    buying: Buying,
) -> Vec<Part<'a>> {
    catalog
        .components_of_type(component_type)
        .map(|component| {
            Part::new(
                catalog,
                component,
                &component.id,
                currency,
                now,
                owned_ids.contains(component.id.as_str()),
                buying,
            )
        })
        .collect()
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

/// As passagens da busca, da combinação mais útil para a menos útil. Juntas, visitam cada combinação e
/// cada prefixo rejeitado uma única vez; sem limite, o resultado é o mesmo de uma enumeração única na
/// ordem do arquivo.
///
/// É essa ordem que impede o limite de combinações de esconder uma recomendação: um catálogo cheio de
/// peças sem compatibilidade confirmada gastaria o limite inteiro antes de chegar às confirmadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Pass {
    /// Pode ser recomendada: peças recomendáveis, tudo confirmado e dentro do orçamento (C-12; A-01, A-02).
    Recommendable,
    /// O mesmo, acima do orçamento: é daqui que sai o próximo upgrade.
    OverBudget,
    /// O resto: compatibilidade por confirmar, preço vencido, peça esgotada ou ficha em conflito.
    Remaining,
}

impl Pass {
    /// Atalho para nem visitar a peça que só serve na última passagem.
    fn admits(self, part: &Part<'_>) -> bool {
        self == Self::Remaining || part.recommendable
    }

    /// Limite do total de combinações até o fim desta passagem; zero significa ilimitado.
    fn limit(self, max_combos: u64) -> u64 {
        if self == Self::Remaining {
            max_combos
        } else {
            max_combos.saturating_mul(CONFIRMED_LIMIT_FACTOR)
        }
    }
}

/// O começo de uma combinação: a primeira passagem em que ela cabe e quanto já custa. Acrescentar peça
/// nunca devolve o prefixo a uma passagem anterior.
#[derive(Debug, Clone, Copy)]
struct Prefix {
    pass: Pass,
    cents: u128,
    budget_cents: u128,
}

impl Prefix {
    fn new(budget_cents: u128) -> Self {
        Self {
            pass: Pass::Recommendable,
            cents: 0,
            budget_cents,
        }
    }

    fn with(mut self, part: &Part<'_>) -> Self {
        self.cents += u128::from(part.cents);
        if !part.recommendable {
            self.pass = Pass::Remaining;
        } else if self.cents > self.budget_cents {
            self.pass = self.pass.max(Pass::OverBudget);
        }
        self
    }

    fn checked(mut self, status: CompatStatus) -> Self {
        if status == CompatStatus::Unknown {
            self.pass = Pass::Remaining;
        }
        self
    }
}

/// Um kit que esta pessoa pode comprar. O preço inteiro fica no processador, que é o primeiro da
/// combinação; as outras peças dele custam zero, como as que a pessoa já tem.
struct KitOption<'a> {
    kit: &'a Kit,
    cpu: Part<'a>,
    /// Com a posição em `Space::motherboards`, `rams` e `coolers`.
    motherboard: (usize, Part<'a>),
    ram: Option<(usize, Part<'a>)>,
    cooler: Option<(usize, Part<'a>)>,
}

/// Peças e verificações por par já calculadas; valem para todas as passagens.
struct Space<'a> {
    kits: Vec<KitOption<'a>>,
    cpus: Vec<Part<'a>>,
    motherboards: Vec<Part<'a>>,
    rams: Vec<Part<'a>>,
    storages: Vec<Part<'a>>,
    gpus: Vec<(Part<'a>, CompatResult)>,
    coolers: Vec<Part<'a>>,
    cases: Vec<Part<'a>>,
    psus: Vec<(Part<'a>, PsuWattage)>,
    ram_checks: Vec<Vec<CompatResult>>,
    case_checks: Vec<Vec<CompatResult>>,
    /// Por placa de vídeo e, dentro dela, por gabinete.
    gpu_case_fits: Vec<Vec<GpuCaseFit>>,
    /// Por cooler e, dentro dele, por gabinete.
    cooler_case_checks: Vec<Vec<CompatResult>>,
    /// O cooler foi fixado: entra na montagem mesmo com CPU que traz um na caixa.
    cooler_pinned: bool,
    /// A placa de vídeo foi fixada: entra na montagem mesmo com CPU que documenta iGPU.
    gpu_pinned: bool,
}

/// Uma forma de refrigerar um processador, com as verificações já feitas.
struct Cooling<'s, 'a> {
    /// `None` para o cooler que vem na caixa.
    part: Option<&'s Part<'a>>,
    check: CompatResult,
    /// Por gabinete.
    fits: Cow<'s, [CompatResult]>,
}

/// O que a busca acumula. `combos` soma as passagens: o limite vale para o total.
struct Collector<'a> {
    candidates: Vec<Candidate<'a>>,
    rejected: Vec<Rejection>,
    combos: u64,
    max_combos: u64,
    limit_reached: bool,
    /// Para na primeira montagem recomendada: basta saber que ela existe.
    first_only: bool,
}

impl<'a> Space<'a> {
    fn new(
        catalog: &'a Catalog,
        currency: Currency,
        now: i64,
        pins: &[&Component],
        owned_ids: &HashSet<&str>,
        buying: Buying,
    ) -> Self {
        // Peça que a pessoa já tem não volta a ser comprada dentro de um kit, e o modo seguro não leva
        // kit com aviso.
        let kits: Vec<&'a Kit> = catalog
            .kits
            .iter()
            .filter(|kit| {
                catalog.offer_for(&kit.id, currency, buying, now).is_some()
                    && (kit.risks.is_empty() || !buying.store_sold_only)
                    && !kit
                        .component_ids
                        .iter()
                        .any(|id| owned_ids.contains(id.as_str()))
            })
            .collect();
        let parts = |component_type| {
            let mut parts = parts_of(catalog, component_type, currency, now, owned_ids, buying);
            // Só com vendedor garantido, peça que ele não vende nem entra na busca. A fixada fica, sem preço.
            parts.retain_mut(|part| {
                let id = &part.component.id;
                if !part.price_missing || pins.iter().any(|pin| pin.id == *id) {
                    return true;
                }
                part.only_in_kit = kits.iter().any(|kit| kit.contains(id));
                part.only_in_kit || !buying.store_sold_only
            });
            parts
        };
        let mut cpus = parts(ComponentType::Cpu);
        let mut motherboards = parts(ComponentType::Motherboard);
        let mut rams = parts(ComponentType::Ram);
        let mut storages = parts(ComponentType::Storage);
        let mut gpus: Vec<(Part<'a>, CompatResult)> = parts(ComponentType::Gpu)
            .into_iter()
            .map(|part| {
                let check = check_gpu(Some(part.component));
                (part, check)
            })
            .collect();
        let mut coolers = parts(ComponentType::Cooler);
        let mut cases = parts(ComponentType::Case);
        let mut psus: Vec<(Part<'a>, PsuWattage)> = parts(ComponentType::Psu)
            .into_iter()
            .map(|part| {
                let wattage = psu_wattage(part.component);
                (part, wattage)
            })
            .collect();
        let mut gpu_pinned = false;
        let mut cooler_pinned = false;
        for pin in pins {
            match pin.component_type {
                ComponentType::Cpu => cpus.retain(|part| part.component.id == pin.id),
                ComponentType::Motherboard => {
                    motherboards.retain(|part| part.component.id == pin.id);
                }
                ComponentType::Ram => rams.retain(|part| part.component.id == pin.id),
                ComponentType::Storage => storages.retain(|part| part.component.id == pin.id),
                ComponentType::Gpu => {
                    gpu_pinned = true;
                    gpus.retain(|(part, _)| part.component.id == pin.id);
                }
                ComponentType::Cooler => {
                    cooler_pinned = true;
                    coolers.retain(|part| part.component.id == pin.id);
                }
                ComponentType::Case => cases.retain(|part| part.component.id == pin.id),
                ComponentType::Psu => psus.retain(|(part, _)| part.component.id == pin.id),
                ComponentType::Other => {}
            }
        }
        let ram_checks = motherboards
            .iter()
            .map(|board| {
                rams.iter()
                    .map(|ram| check_ram(Some(board.component), &[ram.component]))
                    .collect()
            })
            .collect();
        let case_checks = motherboards
            .iter()
            .map(|board| {
                cases
                    .iter()
                    .map(|case| check_case(Some(board.component), Some(case.component)))
                    .collect()
            })
            .collect();
        let gpu_case_fits = gpus
            .iter()
            .map(|(gpu, _)| {
                cases
                    .iter()
                    .map(|case| gpu_case_fit(gpu.component, case.component))
                    .collect()
            })
            .collect();
        let cooler_case_checks = coolers
            .iter()
            .map(|cooler| {
                cases
                    .iter()
                    .map(|case| check_cooler_case(Some(cooler.component), Some(case.component)))
                    .collect()
            })
            .collect();
        let kits = kits
            .into_iter()
            .filter_map(|kit| {
                let find = |parts: &[Part<'a>]| {
                    parts
                        .iter()
                        .enumerate()
                        .find(|(_, part)| kit.contains(&part.component.id))
                        .map(|(index, part)| (index, part.component))
                };
                // Já paga: vem no preço do kit.
                let paid = |component: &'a Component| {
                    Part::new(catalog, component, &kit.id, currency, now, true, buying)
                };
                let cpu = find(&cpus)?.1;
                let (board_index, board) = find(&motherboards)?;
                let ram = find(&rams);
                let cooler = find(&coolers);
                // Outra peça foi fixada no lugar de uma do kit.
                if kit.component_ids.len()
                    != 2 + usize::from(ram.is_some()) + usize::from(cooler.is_some())
                {
                    return None;
                }
                Some(KitOption {
                    kit,
                    cpu: Part::new(catalog, cpu, &kit.id, currency, now, false, buying),
                    motherboard: (board_index, paid(board)),
                    ram: ram.map(|(index, ram)| (index, paid(ram))),
                    cooler: cooler.map(|(index, cooler)| (index, paid(cooler))),
                })
            })
            .collect();
        Self {
            kits,
            cpus,
            storages,
            gpus,
            coolers,
            psus,
            motherboards,
            rams,
            cases,
            ram_checks,
            case_checks,
            gpu_case_fits,
            cooler_case_checks,
            cooler_pinned,
            gpu_pinned,
        }
    }

    /// As opções de cooler de um processador. O do kit ou o que vem na caixa dispensa a compra; outro só
    /// entra se a pessoa o fixou.
    fn cooling_options<'s>(
        &'s self,
        cpu: &Component,
        kit: Option<&'s KitOption<'a>>,
    ) -> Vec<Cooling<'s, 'a>> {
        if let Some((index, cooler)) = kit.and_then(|kit| kit.cooler.as_ref()) {
            return vec![Cooling {
                part: Some(cooler),
                check: check_cooler(Some(cpu), Some(cooler.component)),
                fits: Cow::Borrowed(&self.cooler_case_checks[*index]),
            }];
        }
        if let Some(included) = &cpu.included_cooler
            && !self.cooler_pinned
        {
            return vec![Cooling {
                part: None,
                check: check_included_cooler(),
                fits: self
                    .cases
                    .iter()
                    .map(|case| check_included_cooler_case(included, case.component))
                    .collect(),
            }];
        }
        self.coolers
            .iter()
            .zip(&self.cooler_case_checks)
            .filter(|(cooler, _)| !cooler.only_in_kit)
            .map(|(cooler, fits)| Cooling {
                part: Some(cooler),
                check: check_cooler(Some(cpu), Some(cooler.component)),
                fits: Cow::Borrowed(fits),
            })
            .collect()
    }

    /// O produto das listas limita o total, e o limite de combinações o corta.
    fn capacity(&self, max_combos: u64) -> usize {
        let upper_bound = [
            self.cpus.len(),
            self.motherboards.len(),
            self.rams.len(),
            self.storages.len(),
            self.coolers.len().max(1),
            self.cases.len(),
            self.psus.len(),
        ]
        .iter()
        .fold(1_u64, |product, &size| product.saturating_mul(size as u64));
        let limit = if max_combos > 0 {
            max_combos
        } else {
            DEFAULT_MAX_COMBOS
        };
        usize::try_from(upper_bound.min(limit)).unwrap_or(0)
    }

    /// Produto cartesiano com poda, restrito às peças que a passagem admite. Devolve `false` quando
    /// o limite de combinações foi atingido.
    #[allow(clippy::too_many_lines)]
    fn enumerate(&self, pass: Pass, budget_cents: u128, out: &mut Collector<'a>) -> bool {
        let limit = pass.limit(out.max_combos);
        let available = |parts: &'_ [Part<'a>]| -> Vec<usize> {
            (0..parts.len())
                .filter(|&index| !parts[index].only_in_kit)
                .collect()
        };
        let (all_boards, all_rams) = (available(&self.motherboards), available(&self.rams));
        let kits = self.kits.iter().map(|kit| (&kit.cpu, Some(kit)));
        let loose = self.cpus.iter().filter(|part| !part.only_in_kit);
        for (cpu, kit) in kits
            .chain(loose.map(|part| (part, None)))
            .filter(|(part, _)| pass.admits(part))
        {
            // Para a passagem, o que os avisos do kit cobrem vale como resolvido.
            let settle = |check: &CompatResult| {
                if kit.is_some_and(|kit| kit.kit.accepts(check.code)) {
                    CompatStatus::Confirmed
                } else {
                    check.status
                }
            };
            let boards: Vec<(usize, &Part<'a>)> = kit.map_or_else(
                || {
                    all_boards
                        .iter()
                        .map(|&index| (index, &self.motherboards[index]))
                        .collect()
                },
                |kit| vec![(kit.motherboard.0, &kit.motherboard.1)],
            );
            let rams: Vec<(usize, &Part<'a>)> = kit.and_then(|kit| kit.ram.as_ref()).map_or_else(
                || {
                    all_rams
                        .iter()
                        .map(|&index| (index, &self.rams[index]))
                        .collect()
                },
                |(index, ram)| vec![(*index, ram)],
            );
            let cpu_prefix = Prefix::new(budget_cents).with(cpu);
            if cpu_prefix.pass > pass {
                continue;
            }
            let gpu_options: Vec<Option<(usize, &(Part<'a>, CompatResult))>> =
                if !self.gpu_pinned && cpu_has_integrated_graphics(cpu.component).0 == Some(true) {
                    // Com gráficos integrados, a placa dedicada é opcional: as duas formas entram.
                    std::iter::once(None)
                        .chain(
                            self.gpus
                                .iter()
                                .enumerate()
                                .filter(|(_, (part, _))| pass.admits(part))
                                .map(Some),
                        )
                        .collect()
                } else if self.gpus.is_empty() {
                    if pass == cpu_prefix.pass {
                        out.rejected.push(Rejection {
                            reason: "missing_required",
                            detail: Cow::Borrowed("gpu"),
                        });
                    }
                    continue;
                } else {
                    // Sem iGPU comprovada, uma GPU discreta é o único caminho de vídeo confirmado.
                    // Todas as GPUs entram, e não só a primeira do arquivo.
                    self.gpus
                        .iter()
                        .enumerate()
                        .filter(|(_, (part, _))| pass.admits(part))
                        .map(Some)
                        .collect()
                };
            let coolings = self.cooling_options(cpu.component, kit);
            if coolings.is_empty() {
                if pass == cpu_prefix.pass {
                    out.rejected.push(Rejection {
                        reason: "missing_required",
                        detail: Cow::Borrowed("cooler"),
                    });
                }
                continue;
            }

            for option in gpu_options {
                let gpu = option.map(|(_, (part, _))| part);
                let gpu_check = option.map(|(_, (_, check))| *check);
                let gpu_fits = option.map(|(index, _)| &self.gpu_case_fits[index]);
                let mut gpu_prefix = gpu.map_or(cpu_prefix, |part| cpu_prefix.with(part));
                if gpu_prefix.pass > pass {
                    continue;
                }
                if let Some(check) = gpu_check
                    && check.status == CompatStatus::Incompatible
                {
                    if pass == gpu_prefix.pass {
                        out.rejected.push(incompatible(check.reason));
                    }
                    continue;
                }
                if let Some(check) = gpu_check {
                    gpu_prefix = gpu_prefix.checked(check.status);
                }

                for &(board_index, board) in boards.iter().filter(|(_, part)| pass.admits(part)) {
                    let board_prefix = gpu_prefix.with(board);
                    if board_prefix.pass > pass {
                        continue;
                    }
                    let cpu_board =
                        check_cpu_motherboard(Some(cpu.component), Some(board.component));
                    if cpu_board.status == CompatStatus::Incompatible {
                        if pass == board_prefix.pass {
                            out.rejected.push(incompatible(cpu_board.reason));
                        }
                        continue;
                    }
                    let board_prefix = board_prefix.checked(settle(&cpu_board));
                    for &(ram_index, ram) in rams.iter().filter(|(_, part)| pass.admits(part)) {
                        let ram_check = &self.ram_checks[board_index][ram_index];
                        let ram_prefix = board_prefix.with(ram);
                        if ram_prefix.pass > pass {
                            continue;
                        }
                        if ram_check.status == CompatStatus::Incompatible {
                            if pass == ram_prefix.pass {
                                out.rejected.push(incompatible(ram_check.reason));
                            }
                            continue;
                        }
                        let ram_prefix = ram_prefix.checked(settle(ram_check));
                        for storage in self.storages.iter().filter(|part| pass.admits(part)) {
                            let storage_prefix = ram_prefix.with(storage);
                            if storage_prefix.pass > pass {
                                continue;
                            }
                            for cooling in coolings
                                .iter()
                                .filter(|cooling| cooling.part.is_none_or(|part| pass.admits(part)))
                            {
                                let cooler_prefix = cooling
                                    .part
                                    .map_or(storage_prefix, |part| storage_prefix.with(part));
                                if cooler_prefix.pass > pass {
                                    continue;
                                }
                                if cooling.check.status == CompatStatus::Incompatible {
                                    if pass == cooler_prefix.pass {
                                        out.rejected.push(incompatible(cooling.check.reason));
                                    }
                                    continue;
                                }
                                let cooler_prefix = cooler_prefix.checked(settle(&cooling.check));
                                for (case_index, ((case, case_check), height_check)) in self
                                    .cases
                                    .iter()
                                    .zip(&self.case_checks[board_index])
                                    .zip(cooling.fits.iter())
                                    .enumerate()
                                    .filter(|(_, ((part, _), _))| pass.admits(part))
                                {
                                    let length_check =
                                        gpu_fits.and_then(|fits| match fits[case_index] {
                                            GpuCaseFit::Checked(check) => Some(check),
                                            GpuCaseFit::Unverified { .. } => None,
                                        });
                                    let case_prefix = cooler_prefix.with(case);
                                    if case_prefix.pass > pass {
                                        continue;
                                    }
                                    let case_checks = [
                                        Some(case_check),
                                        Some(height_check),
                                        length_check.as_ref(),
                                    ]
                                    .into_iter()
                                    .flatten();
                                    if let Some(check) = case_checks
                                        .clone()
                                        .find(|check| check.status == CompatStatus::Incompatible)
                                    {
                                        if pass == case_prefix.pass {
                                            out.rejected.push(incompatible(check.reason));
                                        }
                                        continue;
                                    }

                                    let mut case_prefix = case_checks
                                        .fold(case_prefix, |prefix, check| {
                                            prefix.checked(settle(check))
                                        });

                                    let load = [cpu, board, ram, storage, case]
                                        .into_iter()
                                        .chain(cooling.part)
                                        .chain(gpu);
                                    let mut subtotal: u128 = if cooling.part.is_none() {
                                        u128::from(
                                            category_allowance_watts(ComponentType::Cooler)
                                                .unwrap_or(0),
                                        )
                                    } else {
                                        0
                                    };
                                    let mut power_missing = false;
                                    for part in load {
                                        subtotal += u128::from(part.watts);
                                        power_missing |= part.power_missing;
                                    }
                                    if power_missing {
                                        case_prefix.pass = Pass::Remaining;
                                    }
                                    if case_prefix.pass > pass {
                                        continue;
                                    }
                                    let required =
                                        subtotal + margin_watts(subtotal, SAFETY_MARGIN_PERCENT);

                                    let checks = [
                                        Some(&cpu_board),
                                        Some(ram_check),
                                        Some(&cooling.check),
                                        Some(case_check),
                                        Some(height_check),
                                        gpu_check.as_ref(),
                                        length_check.as_ref(),
                                    ];
                                    let unknown_checks = checks
                                        .iter()
                                        .flatten()
                                        .filter(|check| check.status == CompatStatus::Unknown)
                                        .count()
                                        as u8;
                                    let settled = checks
                                        .iter()
                                        .flatten()
                                        .all(|check| settle(check) == CompatStatus::Confirmed);
                                    let compatibility = if unknown_checks > 0 {
                                        CompatStatus::Unknown
                                    } else {
                                        CompatStatus::Confirmed
                                    };

                                    for (psu, wattage) in
                                        self.psus.iter().filter(|(part, _)| pass.admits(part))
                                    {
                                        if case_prefix.with(psu).pass != pass {
                                            // De outra passagem: já contada ou ainda por vir.
                                            continue;
                                        }
                                        out.combos += 1;
                                        if limit > 0 && out.combos > limit {
                                            out.limit_reached = true;
                                            return false;
                                        }
                                        let selection = Selection {
                                            cpu: cpu.component,
                                            motherboard: board.component,
                                            ram: ram.component,
                                            storage: storage.component,
                                            gpu: gpu.map(|part| part.component),
                                            cooler: cooling.part.map(|part| part.component),
                                            case: case.component,
                                            psu: psu.component,
                                        };
                                        let psu_adequacy = classify_adequacy(
                                            *wattage,
                                            required,
                                            gpu.and_then(|part| part.recommended_psu_watts),
                                            power_missing,
                                        );
                                        if psu_adequacy == PsuAdequacy::Insufficient {
                                            // O texto só é montado no caminho raro em que será usado.
                                            let powered = powered_components(&selection);
                                            out.rejected.push(Rejection {
                                                reason: "psu_insufficient",
                                                detail: Cow::Owned(
                                                    evaluate_psu_adequacy(
                                                        Some(psu.component),
                                                        &powered,
                                                    )
                                                    .reason,
                                                ),
                                            });
                                            continue;
                                        }

                                        let mut known_cents: u128 = 0;
                                        let mut price_missing = false;
                                        let mut has_stale_price = false;
                                        let mut has_unavailable_offer = false;
                                        let mut has_unknown_availability = false;
                                        let mut has_incomparable_price = false;
                                        let mut has_spec_conflict = false;
                                        for part in [cpu, board, ram, storage, case, psu]
                                            .into_iter()
                                            .chain(cooling.part)
                                            .chain(gpu)
                                        {
                                            known_cents += u128::from(part.cents);
                                            price_missing |= part.price_missing;
                                            has_stale_price |= part.stale;
                                            has_unavailable_offer |= part.unavailable;
                                            has_unknown_availability |= part.availability_unknown;
                                            has_incomparable_price |= part.incomparable;
                                            has_spec_conflict |= part.conflict;
                                        }
                                        let total_cents = (!price_missing).then_some(known_cents);
                                        let financial = financial_status(total_cents, budget_cents);
                                        let recommendation_status = Eligibility {
                                            compatible: settled,
                                            psu_adequacy,
                                            total_known: total_cents.is_some(),
                                            financial_status: financial,
                                            has_missing_price: price_missing,
                                            has_stale_price,
                                            has_unavailable_offer,
                                            has_unknown_availability,
                                            has_incomparable_price,
                                            has_spec_conflict,
                                        }
                                        .recommendation_status();

                                        out.candidates.push(Candidate {
                                            id: build_id(&selection),
                                            selection,
                                            kit: kit.map(|kit| kit.kit),
                                            key: RankKey::new(
                                                recommendation_status,
                                                settled,
                                                psu_adequacy,
                                                financial,
                                                total_cents,
                                            ),
                                            compatibility,
                                            settled,
                                            psu_adequacy,
                                            financial_status: financial,
                                            recommendation_status,
                                            total_cents,
                                            unknown_checks,
                                            has_stale_price,
                                            has_unavailable_offer,
                                            has_unknown_availability,
                                            has_incomparable_price,
                                            has_spec_conflict,
                                        });
                                        if out.first_only
                                            && recommendation_status
                                                == RecommendationStatus::Recommended
                                        {
                                            return false;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        true
    }

    /// Se alguma montagem deste espaço pode ser recomendada, sem limite de orçamento.
    fn has_recommendation(&self) -> bool {
        // Sem fonte, SSD ou gabinete que sirva, percorrer o resto não muda a resposta.
        let any = |parts: &[Part<'a>]| parts.iter().any(|part| part.recommendable);
        if !any(&self.storages)
            || !any(&self.cases)
            || !self.psus.iter().any(|(part, _)| part.recommendable)
        {
            return false;
        }
        let mut out = Collector {
            candidates: Vec::new(),
            rejected: Vec::new(),
            combos: 0,
            max_combos: 0,
            limit_reached: false,
            first_only: true,
        };
        !self.enumerate(Pass::Recommendable, u128::MAX, &mut out)
    }
}

/// O que dá para fazer hoje com a peça. A resposta sai da própria busca, com a peça fixada, então nunca
/// contradiz as recomendações. Vale para a compra comum: qualquer vendedor, no cartão.
pub fn build_status(catalog: &Catalog, component: &Component, now_utc_micros: i64) -> BuildStatus {
    let brings = |kit: &Kit| kit.contains(&component.id);
    let loose = catalog.is_for_sale(&component.id, now_utc_micros);
    let in_kit = catalog
        .kits
        .iter()
        .any(|kit| brings(kit) && catalog.is_for_sale(&kit.id, now_utc_micros));
    if !loose && !in_kit {
        return BuildStatus::Unavailable;
    }
    let component_type = component.component_type;
    if component_type != ComponentType::Gpu && !REQUIRED_ORDER.contains(&component_type) {
        return BuildStatus::Unconfirmed;
    }
    let space = || {
        Space::new(
            catalog,
            Currency::Brl,
            now_utc_micros,
            &[component],
            &HashSet::new(),
            Buying::default(),
        )
    };
    if loose {
        // Avulsa: um kit que não traz a peça ainda pode completar o PC, se não tiver nada por confirmar.
        let mut space = space();
        space
            .kits
            .retain(|option| !brings(option.kit) && option.kit.accepts.is_empty());
        if space.has_recommendation() {
            return BuildStatus::Ready;
        }
    }
    if in_kit {
        let mut space = space();
        space.kits.retain(|option| brings(option.kit));
        space.cpus.clear();
        if space.has_recommendation() {
            return BuildStatus::KitOnly;
        }
    }
    BuildStatus::Unconfirmed
}

/// Produto cartesiano com poda, em três passagens; `max_combos == 0` significa ilimitado. Cada
/// combinação incompatível gera uma rejeição, inclusive repetida: as contagens aparecem em
/// `NO_CONFIG_MATCH`.
///
/// A primeira passagem percorre só o que pode ser recomendado, a segunda o que só passa do orçamento, e a
/// terceira o restante, cada uma na ordem do arquivo. Assim o limite não corta recomendações possíveis por
/// causa da posição de uma peça no catálogo.
/// Sem limite, candidatos e rejeições são os de uma enumeração única; `tests/engine_coverage.rs`
/// confere isso.
///
/// As regras são funções puras dos componentes, então cada par é avaliado uma vez; a rejeição
/// continua sendo registrada por ocorrência.
pub fn search_at<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    max_combos: u64,
    now_utc_micros: i64,
) -> Result<Search<'a>, MountOptionError> {
    let (must_pins, owned_pins) = resolve_fixated(
        catalog,
        &request.must_use_existing,
        &request.owned_component_ids,
    )?;
    let mut pins = must_pins;
    pins.extend(owned_pins);
    let owned_ids: HashSet<&str> = request
        .owned_component_ids
        .iter()
        .map(String::as_str)
        .collect();
    let has_included_cooler = catalog
        .components_of_type(ComponentType::Cpu)
        .any(|cpu| cpu.included_cooler.is_some());
    for required in REQUIRED_ORDER {
        if required == ComponentType::Cooler && has_included_cooler {
            continue;
        }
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

    let space = Space::new(
        catalog,
        request.currency,
        now_utc_micros,
        &pins,
        &owned_ids,
        request.buying(),
    );
    // Reservar evita realocar e copiar a lista enquanto ela cresce.
    let mut out = Collector {
        candidates: Vec::with_capacity(space.capacity(max_combos)),
        rejected: Vec::new(),
        combos: 0,
        max_combos,
        limit_reached: false,
        first_only: false,
    };
    for pass in [Pass::Recommendable, Pass::OverBudget, Pass::Remaining] {
        if !space.enumerate(pass, request.budget_cents, &mut out) {
            break;
        }
    }

    let mut candidates = out.candidates;
    candidates.sort_unstable_by(|left, right| {
        left.key
            .cmp(&right.key)
            .then_with(|| left.id.cmp(&right.id))
    });
    // As mesmas peças podem ser compradas avulsas ou no kit: fica o jeito que vale mais a pena.
    let in_kit: HashSet<String> = candidates
        .iter()
        .filter(|candidate| candidate.kit.is_some())
        .map(|candidate| candidate.id.clone())
        .collect();
    if !in_kit.is_empty() {
        let mut seen = HashSet::new();
        candidates.retain(|candidate| {
            !in_kit.contains(&candidate.id) || seen.insert(candidate.id.clone())
        });
    }
    Ok(Search {
        candidates,
        rejected: out.rejected,
        limit_reached: out.limit_reached,
    })
}

fn selected_components<'a>(selection: &Selection<'a>) -> Vec<&'a Component> {
    let mut selected = vec![
        selection.cpu,
        selection.motherboard,
        selection.ram,
        selection.storage,
    ];
    selected.extend(selection.gpu);
    selected.extend(selection.cooler);
    selected.extend([selection.case, selection.psu]);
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
    powered.extend(selection.cooler);
    powered.push(selection.case);
    powered
}

/// IDs dos componentes escolhidos, na ordem CPU, placa-mãe, RAM, armazenamento, GPU, cooler, gabinete e
/// fonte.
fn build_id(selection: &Selection<'_>) -> String {
    let parts = [
        Some(selection.cpu),
        Some(selection.motherboard),
        Some(selection.ram),
        Some(selection.storage),
        selection.gpu,
        selection.cooler,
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
    unavailable: Vec<&'a str>,
    availability_unknown: Vec<&'a str>,
    incomparable: Vec<&'a str>,
}

/// O subtotal conhecido inclui só preços na moeda pedida. Preço ausente nunca vale zero no total, e
/// preços em outras moedas não contam, não são convertidos e aparecem em `incomparable`. Peças que
/// a pessoa já tem são ignoradas por completo: não somam, não faltam e não vencem.
fn calculate_costs<'a>(
    catalog: &'a Catalog,
    components: &[&'a Component],
    kit: Option<&'a Kit>,
    currency: Currency,
    now_utc_micros: i64,
    owned_ids: &HashSet<&str>,
    buying: Buying,
) -> Costs<'a> {
    let mut subtotal = Money::new(0, currency);
    let mut missing = Vec::new();
    let mut stale = Vec::new();
    let mut aging = Vec::new();
    let mut freshness: Option<PriceFreshness> = None;
    let mut oldest: Option<(i64, &'a str)> = None;
    let mut unavailable = Vec::new();
    let mut availability_unknown = Vec::new();
    let mut incomparable = Vec::new();

    // O que se compra: cada oferta e as peças que ela traz. O kit é uma compra só.
    let mut purchases: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
    for component in components {
        let id = component.id.as_str();
        if owned_ids.contains(id) || kit.is_some_and(|kit| kit.contains(id)) {
            continue;
        }
        purchases.push((id, vec![id]));
    }
    if let Some(kit) = kit {
        let ids = kit.component_ids.iter().map(String::as_str).collect();
        purchases.push((&kit.id, ids));
    }

    for (offer_of, ids) in purchases {
        let Some(price) = catalog.offer_for(offer_of, currency, buying, now_utc_micros) else {
            missing.extend(&ids);
            if catalog.has_price_in_other_currency(offer_of, currency) {
                incomparable.extend(&ids);
            }
            continue;
        };
        subtotal = subtotal
            .checked_add(Money::new(
                u128::from(price.cents_when(buying.pay_with_pix)),
                currency,
            ))
            .expect("o preço selecionado está na moeda do subtotal");
        let state = catalog.price_freshness(price, now_utc_micros);
        match state {
            Some(PriceFreshness::Stale) => stale.extend(&ids),
            Some(PriceFreshness::Aging) => aging.extend(&ids),
            Some(PriceFreshness::Fresh) | None => {}
        }
        freshness = freshness.max(state);
        if let Some(observed) = price.observed_utc_micros()
            && oldest.is_none_or(|(current, _)| observed < current)
        {
            oldest = Some((observed, price.last_updated_iso8601.as_str()));
        }
        match price.in_stock {
            Some(true) => {}
            Some(false) => unavailable.extend(&ids),
            None => availability_unknown.extend(&ids),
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
        unavailable,
        availability_unknown,
        incomparable,
    }
}

/// O aviso de comprimento não conferido, no formato das respostas.
pub(super) fn unverified_length(fit: Option<GpuCaseFit>) -> Option<UnverifiedGpuLength> {
    match fit? {
        GpuCaseFit::Checked(_) => None,
        GpuCaseFit::Unverified { max_length_mm } => Some(UnverifiedGpuLength { max_length_mm }),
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

    // Só vale o cooler da caixa quando nenhum outro foi escolhido.
    let included = selection
        .cpu
        .included_cooler
        .as_ref()
        .filter(|_| selection.cooler.is_none());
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
            included.map_or_else(
                || check_cooler(Some(selection.cpu), selection.cooler),
                |_| check_included_cooler(),
            ),
        ),
        RuleCheck::from_compat(
            "case",
            check_case(Some(selection.motherboard), Some(selection.case)),
        ),
        RuleCheck::from_compat(
            "cooler_case",
            included.map_or_else(
                || check_cooler_case(selection.cooler, Some(selection.case)),
                |cooler| check_included_cooler_case(cooler, selection.case),
            ),
        ),
    ];
    if selection.gpu.is_some() {
        checks.push(RuleCheck::from_compat("gpu", check_gpu(selection.gpu)));
    }
    let gpu_fit = selection.gpu.map(|gpu| gpu_case_fit(gpu, selection.case));
    if let Some(GpuCaseFit::Checked(check)) = gpu_fit {
        checks.push(RuleCheck::from_compat("gpu_case", check));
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
    let owned_ids: HashSet<&str> = request
        .owned_component_ids
        .iter()
        .map(String::as_str)
        .collect();
    let owned_component_ids: Vec<&'a str> = selected
        .iter()
        .filter(|component| owned_ids.contains(component.id.as_str()))
        .map(|component| component.id.as_str())
        .collect();
    let costs = calculate_costs(
        catalog,
        &selected,
        candidate.kit,
        request.currency,
        now_utc_micros,
        &owned_ids,
        request.buying(),
    );
    let financial = financial_status(
        costs.total.map(|total| total.amount_cents),
        request.budget_cents,
    );
    let spec_conflict_component_ids: Vec<&'a str> = selected
        .iter()
        .filter(|component| !component.spec_conflicts.is_empty())
        .map(|component| component.id.as_str())
        .collect();
    let settled = checks.iter().all(|check| {
        check.status == CompatStatus::Confirmed
            || candidate.kit.is_some_and(|kit| kit.accepts(check.code))
    });
    let recommendation_status = Eligibility {
        compatible: settled,
        psu_adequacy: psu_assessment.adequacy,
        total_known: costs.total.is_some(),
        financial_status: financial,
        has_missing_price: !costs.missing.is_empty(),
        has_stale_price: !costs.stale.is_empty(),
        has_unavailable_offer: !costs.unavailable.is_empty(),
        has_unknown_availability: !costs.availability_unknown.is_empty(),
        has_incomparable_price: !costs.incomparable.is_empty(),
        has_spec_conflict: !spec_conflict_component_ids.is_empty(),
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
        settled,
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
        unavailable_component_ids: costs.unavailable,
        availability_unknown_component_ids: costs.availability_unknown,
        incomparable_price_component_ids: costs.incomparable,
        spec_conflict_component_ids,
        owned_component_ids,
        kit: candidate.kit.and_then(|kit| {
            let offer =
                catalog.offer_for(&kit.id, request.currency, request.buying(), now_utc_micros)?;
            Some(KitPurchase {
                kit,
                offer,
                freshness: catalog.price_freshness(offer, now_utc_micros),
            })
        }),
        cpu_support: selection.motherboard.cpu_support_for(selection.cpu),
        gpu_length_unverified: unverified_length(gpu_fit),
        gpu_outpaces_cpu: outpaced(candidate),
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
