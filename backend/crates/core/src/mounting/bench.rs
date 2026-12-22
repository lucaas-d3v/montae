//! Avaliação de peças escolhidas à mão, inclusive com a montagem incompleta.
//!
//! Usa as mesmas regras do motor, mas não gera combinações: só verifica os pares presentes. O que falta
//! aparece em `missing_component_types`, e nunca como peça compatível.

use std::collections::BTreeSet;

use super::build::BuildConfig;
use super::generator::{materialize, search_at, unverified_length};
use super::picks::gpu_outpaces_cpu;
use crate::catalog::Catalog;
use crate::compatibility::power::evaluate_psu_adequacy;
use crate::compatibility::rules::{
    GpuCaseFit, check_case, check_cooler, check_cooler_case, check_cpu_motherboard, check_gpu,
    check_included_cooler, check_included_cooler_case, check_ram, cpu_has_integrated_graphics,
    gpu_case_fit,
};
use crate::domain::compat::RuleCheck;
use crate::domain::component::{Component, CpuSupport, IncludedCooler, UnverifiedGpuLength};
use crate::domain::enums::{CompatStatus, ComponentType, PsuAdequacy};
use crate::domain::mount::{Buying, MountRequest};
use crate::domain::power::PowerAssessment;

/// Por que a lista de peças não pode ser avaliada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchError {
    UnknownComponent(String),
    /// O motor trabalha com uma peça por categoria.
    DuplicateType(ComponentType),
    /// Categoria sem lugar numa montagem.
    UnsupportedType(String),
    /// Peça marcada como "já tenho" que não está entre as escolhidas.
    OwnedNotChosen(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchAssessment<'a> {
    /// Resumo das verificações feitas; `None` quando nenhuma pôde ser feita com as peças presentes.
    pub compatibility: Option<CompatStatus>,
    pub checks: Vec<RuleCheck>,
    /// Categorias que faltam para uma montagem completa, na ordem do motor.
    pub missing_component_types: Vec<ComponentType>,
    /// Só existe com a montagem completa ou quando a fonte já é insuficiente para as peças presentes:
    /// uma peça a mais só acrescenta carga, então "adequada" seria prematuro antes disso.
    pub psu_assessment: Option<PowerAssessment<'a>>,
    pub spec_conflict_component_ids: Vec<&'a str>,
    /// O que a placa escolhida diz do processador escolhido.
    pub cpu_support: Option<&'a CpuSupport>,
    /// Placa de vídeo e gabinete escolhidos, sem medida para conferir.
    pub gpu_length_unverified: Option<UnverifiedGpuLength>,
    /// A placa de vídeo escolhida rende menos do que poderia com o processador escolhido.
    pub gpu_outpaces_cpu: bool,
}

/// Uma peça por categoria.
#[derive(Default)]
struct Bench<'a> {
    cpu: Option<&'a Component>,
    motherboard: Option<&'a Component>,
    ram: Option<&'a Component>,
    storage: Option<&'a Component>,
    gpu: Option<&'a Component>,
    cooler: Option<&'a Component>,
    case: Option<&'a Component>,
    psu: Option<&'a Component>,
}

impl<'a> Bench<'a> {
    fn new(catalog: &'a Catalog, component_ids: &[String]) -> Result<Self, BenchError> {
        let mut bench = Self::default();
        for id in component_ids {
            let component = catalog
                .component_by_id(id)
                .ok_or_else(|| BenchError::UnknownComponent(id.clone()))?;
            let slot = match component.component_type {
                ComponentType::Cpu => &mut bench.cpu,
                ComponentType::Motherboard => &mut bench.motherboard,
                ComponentType::Ram => &mut bench.ram,
                ComponentType::Storage => &mut bench.storage,
                ComponentType::Gpu => &mut bench.gpu,
                ComponentType::Cooler => &mut bench.cooler,
                ComponentType::Case => &mut bench.case,
                ComponentType::Psu => &mut bench.psu,
                ComponentType::Other => return Err(BenchError::UnsupportedType(id.clone())),
            };
            if slot.is_some() {
                return Err(BenchError::DuplicateType(component.component_type));
            }
            *slot = Some(component);
        }
        Ok(bench)
    }

    /// O cooler da caixa do processador, quando nenhum outro foi escolhido.
    fn included_cooler(&self) -> Option<&'a IncludedCooler> {
        self.cpu
            .and_then(|cpu| cpu.included_cooler.as_ref())
            .filter(|_| self.cooler.is_none())
    }

    /// As peças que consomem energia, na ordem do motor.
    fn powered(&self) -> Vec<&'a Component> {
        [
            self.cpu,
            self.motherboard,
            self.ram,
            self.storage,
            self.gpu,
            self.cooler,
            self.case,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn gpu_fit(&self) -> Option<GpuCaseFit> {
        self.gpu
            .zip(self.case)
            .map(|(gpu, case)| gpu_case_fit(gpu, case))
    }

    fn checks(&self) -> Vec<RuleCheck> {
        let mut checks = Vec::new();
        if self.cpu.is_some() && self.motherboard.is_some() {
            checks.push(RuleCheck::from_compat(
                "cpu_motherboard",
                check_cpu_motherboard(self.cpu, self.motherboard),
            ));
        }
        if let (Some(_), Some(ram)) = (self.motherboard, self.ram) {
            checks.push(RuleCheck::from_compat(
                "ram",
                check_ram(self.motherboard, &[ram]),
            ));
        }
        if self.cpu.is_some() && self.cooler.is_some() {
            checks.push(RuleCheck::from_compat(
                "cooler",
                check_cooler(self.cpu, self.cooler),
            ));
        } else if self.included_cooler().is_some() && self.motherboard.is_some() {
            // Sem a placa-mãe ainda não há par nenhum para confirmar.
            checks.push(RuleCheck::from_compat("cooler", check_included_cooler()));
        }
        if self.motherboard.is_some() && self.case.is_some() {
            checks.push(RuleCheck::from_compat(
                "case",
                check_case(self.motherboard, self.case),
            ));
        }
        if self.cooler.is_some() && self.case.is_some() {
            checks.push(RuleCheck::from_compat(
                "cooler_case",
                check_cooler_case(self.cooler, self.case),
            ));
        } else if let (Some(cooler), Some(case)) = (self.included_cooler(), self.case) {
            checks.push(RuleCheck::from_compat(
                "cooler_case",
                check_included_cooler_case(cooler, case),
            ));
        }
        if self.gpu.is_some() {
            checks.push(RuleCheck::from_compat("gpu", check_gpu(self.gpu)));
        }
        if let Some(GpuCaseFit::Checked(check)) = self.gpu_fit() {
            checks.push(RuleCheck::from_compat("gpu_case", check));
        }
        checks
    }

    fn missing(&self) -> Vec<ComponentType> {
        // Mesma regra do motor: sem gráficos integrados documentados, a placa de vídeo é obrigatória. Sem
        // processador, ainda não dá para saber.
        let gpu_missing = self.gpu.is_none()
            && self
                .cpu
                .is_some_and(|cpu| cpu_has_integrated_graphics(cpu).0 != Some(true));
        [
            (ComponentType::Cpu, self.cpu.is_none()),
            (ComponentType::Motherboard, self.motherboard.is_none()),
            (ComponentType::Ram, self.ram.is_none()),
            (ComponentType::Storage, self.storage.is_none()),
            (ComponentType::Gpu, gpu_missing),
            (
                ComponentType::Cooler,
                self.cooler.is_none() && self.included_cooler().is_none(),
            ),
            (ComponentType::Case, self.case.is_none()),
            (ComponentType::Psu, self.psu.is_none()),
        ]
        .into_iter()
        .filter_map(|(component_type, missing)| missing.then_some(component_type))
        .collect()
    }
}

/// Uma incompatibilidade comprovada prevalece sobre dado ausente, que prevalece sobre confirmação.
fn summarize(checks: &[RuleCheck]) -> Option<CompatStatus> {
    let has = |status| checks.iter().any(|check| check.status == status);
    if checks.is_empty() {
        None
    } else if has(CompatStatus::Incompatible) {
        Some(CompatStatus::Incompatible)
    } else if has(CompatStatus::Unknown) {
        Some(CompatStatus::Unknown)
    } else {
        Some(CompatStatus::Confirmed)
    }
}

/// Avalia as peças escolhidas. A ordem dos IDs não altera o resultado.
pub fn assess<'a>(
    catalog: &'a Catalog,
    component_ids: &[String],
) -> Result<BenchAssessment<'a>, BenchError> {
    let bench = Bench::new(catalog, component_ids)?;
    let checks = bench.checks();
    let missing_component_types = bench.missing();
    let powered = bench.powered();
    let psu_assessment = bench
        .psu
        .map(|psu| evaluate_psu_adequacy(Some(psu), &powered))
        .filter(|assessment| {
            missing_component_types.is_empty() || assessment.adequacy == PsuAdequacy::Insufficient
        });
    let spec_conflict_component_ids = powered
        .iter()
        .copied()
        .chain(bench.psu)
        .filter(|component| !component.spec_conflicts.is_empty())
        .map(|component| component.id.as_str())
        .collect();
    Ok(BenchAssessment {
        compatibility: summarize(&checks),
        checks,
        missing_component_types,
        psu_assessment,
        spec_conflict_component_ids,
        gpu_length_unverified: unverified_length(bench.gpu_fit()),
        gpu_outpaces_cpu: bench
            .cpu
            .zip(bench.gpu)
            .is_some_and(|(cpu, gpu)| gpu_outpaces_cpu(cpu, gpu)),
        cpu_support: bench
            .motherboard
            .zip(bench.cpu)
            .and_then(|(board, cpu)| board.cpu_support_for(cpu)),
    })
}

/// A montagem feita exatamente das peças escolhidas, avaliada e somada pelo motor. `None` quando falta peça
/// ou quando alguma é comprovadamente incompatível, como o motor faz com as próprias combinações.
pub fn exact_build<'a>(
    catalog: &'a Catalog,
    component_ids: &[String],
    owned_component_ids: &[String],
    buying: Buying,
    now_utc_micros: i64,
) -> Result<Option<BuildConfig<'a>>, BenchError> {
    let bench = Bench::new(catalog, component_ids)?;
    if let Some(id) = owned_component_ids
        .iter()
        .find(|id| !component_ids.contains(id))
    {
        return Err(BenchError::OwnedNotChosen(id.clone()));
    }
    if !bench.missing().is_empty() {
        return Ok(None);
    }
    let owned: BTreeSet<&String> = owned_component_ids.iter().collect();
    // Sem orçamento: aqui a pessoa já escolheu as peças, e o total só informa.
    let request = MountRequest {
        must_use_existing: component_ids
            .iter()
            .filter(|id| !owned.contains(id))
            .cloned()
            .collect(),
        owned_component_ids: owned.iter().map(|&id| id.clone()).collect(),
        pay_with_pix: buying.pay_with_pix,
        store_sold_only: buying.store_sold_only,
        ..MountRequest::new(u128::MAX)
    };
    let found = search_at(catalog, &request, 0, now_utc_micros)
        .expect("a bancada já validou as peças fixadas");
    let chosen: BTreeSet<&str> = component_ids.iter().map(String::as_str).collect();
    // Placa de vídeo e cooler não escolhidos ficam livres na busca: só vale a montagem sem peça a mais.
    Ok(found
        .candidates
        .iter()
        .map(|candidate| materialize(catalog, candidate, &request, now_utc_micros))
        .find(|config| {
            let parts = config.selected_components();
            parts.len() == chosen.len()
                && parts.iter().all(|part| chosen.contains(part.id.as_str()))
        }))
}

/// Como uma peça do catálogo combina com as que já estão na bancada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartOption<'a> {
    pub component_id: &'a str,
    /// `None` quando a bancada ainda não tem peça que combine ou deixe de combinar com esta.
    pub fit: Option<CompatStatus>,
    /// As verificações desta peça que não foram confirmadas.
    pub problems: Vec<RuleCheck>,
    /// O que ainda faltaria para a montagem com esta peça: um processador sem cooler na caixa pede um.
    pub missing_component_types: Vec<ComponentType>,
}

/// As categorias que cada regra compara. `gpu` fica de fora: olha só a própria placa.
fn compared_types(rule: &str) -> &'static [ComponentType] {
    match rule {
        "cpu_motherboard" => &[ComponentType::Cpu, ComponentType::Motherboard],
        "ram" => &[ComponentType::Ram, ComponentType::Motherboard],
        "cooler" => &[ComponentType::Cooler, ComponentType::Cpu],
        "case" => &[ComponentType::Case, ComponentType::Motherboard],
        // O cooler da caixa também precisa caber, então o processador conta.
        "cooler_case" => &[
            ComponentType::Cooler,
            ComponentType::Case,
            ComponentType::Cpu,
        ],
        "gpu_case" => &[ComponentType::Gpu, ComponentType::Case],
        _ => &[],
    }
}

/// Avalia cada peça de `component_type` no lugar da que está na bancada, só pelas regras que a envolvem:
/// um problema entre duas outras peças não é culpa dela.
pub fn options<'a>(
    catalog: &'a Catalog,
    component_ids: &[String],
    component_type: ComponentType,
) -> Result<Vec<PartOption<'a>>, BenchError> {
    // Valida a bancada inteira antes de trocar a peça.
    Bench::new(catalog, component_ids)?;
    let others: Vec<String> = component_ids
        .iter()
        .filter(|id| {
            catalog
                .component_by_id(id)
                .is_some_and(|component| component.component_type != component_type)
        })
        .cloned()
        .collect();
    // Com um cooler comprado, a altura dele no gabinete não depende do processador.
    let cooler_already_chosen = component_type == ComponentType::Cpu
        && others.iter().any(|id| {
            catalog
                .component_by_id(id)
                .is_some_and(|component| component.component_type == ComponentType::Cooler)
        });
    let draws_power = matches!(
        component_type,
        ComponentType::Psu | ComponentType::Cpu | ComponentType::Gpu
    );
    catalog
        .components_of_type(component_type)
        .map(|candidate| {
            let mut chosen = others.clone();
            chosen.push(candidate.id.clone());
            let assessment = assess(catalog, &chosen)?;
            let mut checks: Vec<RuleCheck> = assessment
                .checks
                .into_iter()
                .filter(|check| compared_types(check.rule).contains(&component_type))
                .filter(|check| !(check.rule == "cooler_case" && cooler_already_chosen))
                .collect();
            if draws_power && let Some(psu) = assessment.psu_assessment {
                // A fonte já escolhida só é problema desta peça quando não dá conta; e só a própria fonte
                // merece a confirmação.
                match psu.adequacy {
                    PsuAdequacy::Insufficient => checks.push(RuleCheck {
                        rule: "psu",
                        status: CompatStatus::Incompatible,
                        reason: "psu wattage is below what these parts need",
                        code: psu.code,
                    }),
                    PsuAdequacy::AdequateByModel | PsuAdequacy::Confirmed
                        if component_type == ComponentType::Psu =>
                    {
                        checks.push(RuleCheck {
                            rule: "psu",
                            status: CompatStatus::Confirmed,
                            reason: "psu wattage meets the estimated need",
                            code: "psu_wattage_sufficient",
                        });
                    }
                    _ => {}
                }
            }
            Ok(PartOption {
                component_id: &candidate.id,
                fit: summarize(&checks),
                missing_component_types: assessment.missing_component_types,
                problems: checks
                    .into_iter()
                    .filter(|check| check.status != CompatStatus::Confirmed)
                    .collect(),
            })
        })
        .collect()
}
