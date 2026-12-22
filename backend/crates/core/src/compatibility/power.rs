use super::rules::{get_spec, parse_non_negative_int};
use crate::domain::component::Component;
use crate::domain::enums::{ComponentType, PowerValueBasis, PsuAdequacy};
use crate::domain::power::{
    POWER_METHOD_VERSION, PowerAssessment, PowerComponentEstimate, SAFETY_MARGIN_PERCENT,
    category_allowance_watts, margin_watts, required_watts,
};

const POWER_SPEC_KEYS: [&str; 3] = ["power_draw_watts", "tdp_watts", "consumption_watts"];
const PSU_WATTAGE_KEYS: [&str; 3] = ["wattage", "power_watts", "watts"];

fn published_power(component: &Component) -> Option<(u64, &'static str)> {
    POWER_SPEC_KEYS.iter().find_map(|&key| {
        component
            .specs
            .get(key)
            .and_then(parse_non_negative_int)
            .map(|watts| (watts, key))
    })
}

/// Contribuição de um componente para a carga estimada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerContribution {
    Published {
        watts: u64,
        source: &'static str,
    },
    Allowance {
        watts: u64,
    },
    /// CPU/GPU sem valor publicado: não há allowance.
    Missing,
}

pub fn power_contribution(component: &Component) -> PowerContribution {
    if let Some((watts, source)) = published_power(component) {
        return PowerContribution::Published { watts, source };
    }
    category_allowance_watts(component.component_type).map_or(PowerContribution::Missing, |watts| {
        PowerContribution::Allowance { watts }
    })
}

/// Potência nominal declarada por uma fonte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsuWattage {
    Absent,
    Unparseable,
    Watts(u64),
}

pub fn psu_wattage(psu: &Component) -> PsuWattage {
    match get_spec(psu, &PSU_WATTAGE_KEYS) {
        None => PsuWattage::Absent,
        Some(raw) => parse_non_negative_int(raw).map_or(PsuWattage::Unparseable, PsuWattage::Watts),
    }
}

/// Potência mínima de fonte pedida pelo fabricante da placa de vídeo. Cobre os picos rápidos, que a soma de
/// consumo não enxerga. Sem o dado publicado, vale só a estimativa.
pub fn recommended_psu_watts(component: &Component) -> Option<u64> {
    if component.component_type != ComponentType::Gpu {
        return None;
    }
    get_spec(component, &["recommended_psu_watts"]).and_then(parse_non_negative_int)
}

/// Decisão de `psu-v2`. Um limite inferior acima da fonte é insuficiente mesmo com dados ausentes,
/// porque um dado ausente só pode acrescentar carga.
pub fn classify_adequacy(
    wattage: PsuWattage,
    required_watts: u128,
    gpu_recommended_watts: Option<u64>,
    has_missing_power: bool,
) -> PsuAdequacy {
    match wattage {
        PsuWattage::Absent | PsuWattage::Unparseable => PsuAdequacy::Unknown,
        PsuWattage::Watts(watts)
            if u128::from(watts) < required_watts
                || gpu_recommended_watts.is_some_and(|minimum| watts < minimum) =>
        {
            PsuAdequacy::Insufficient
        }
        PsuWattage::Watts(_) if has_missing_power => PsuAdequacy::Unknown,
        PsuWattage::Watts(_) => PsuAdequacy::AdequateByModel,
    }
}

/// Avalia a fonte com a margem padrão de `psu-v2`.
pub fn evaluate_psu_adequacy<'a>(
    psu: Option<&'a Component>,
    components: &[&'a Component],
) -> PowerAssessment<'a> {
    evaluate_psu_adequacy_with_margin(psu, components, SAFETY_MARGIN_PERCENT)
        .expect("a margem padrão está dentro do limite")
}

/// Avalia a fonte de forma independente da compatibilidade dos componentes (`psu-v2`).
///
/// 1. Cada componente, exceto a fonte, contribui com o valor publicado ou, para
///    placa-mãe/RAM/armazenamento/cooler/gabinete/outros, com a allowance documentada.
/// 2. CPU e GPU não têm allowance: sem valor publicado, a avaliação fica incompleta e `unknown`,
///    salvo se o limite inferior com margem já exceder a potência nominal.
/// 3. A margem é somada à estimativa e comparada à potência nominal, sem inventar eficiência ou
///    picos transitórios.
/// 4. A fonte também precisa atingir a potência mínima pedida pelo fabricante da placa de vídeo.
///
/// `Confirmed` nunca é emitido: todo resultado positivo é uma estimativa.
pub fn evaluate_psu_adequacy_with_margin<'a>(
    psu: Option<&'a Component>,
    components: &[&'a Component],
    safety_margin_percent: u32,
) -> Result<PowerAssessment<'a>, String> {
    let mut estimates = Vec::with_capacity(components.len());
    let mut missing: Vec<&'a str> = Vec::new();
    let mut published_total: u128 = 0;
    let mut allowance_total: u128 = 0;

    for component in components {
        if component.component_type == ComponentType::Psu {
            continue;
        }
        match power_contribution(component) {
            PowerContribution::Published { watts, source } => {
                estimates.push(PowerComponentEstimate {
                    component_id: &component.id,
                    component_type: component.component_type,
                    watts,
                    basis: PowerValueBasis::Published,
                    source,
                });
                published_total += u128::from(watts);
            }
            PowerContribution::Allowance { watts } => {
                estimates.push(PowerComponentEstimate {
                    component_id: &component.id,
                    component_type: component.component_type,
                    watts,
                    basis: PowerValueBasis::ModelEstimate,
                    source: "category_allowance",
                });
                allowance_total += u128::from(watts);
            }
            PowerContribution::Missing => missing.push(&component.id),
        }
    }

    // O cooler que vem na caixa também consome, e a pessoa pode ter trocado por outro.
    if !components
        .iter()
        .any(|component| component.component_type == ComponentType::Cooler)
        && let Some(cpu) = components
            .iter()
            .find(|component| component.included_cooler.is_some())
        && let Some(watts) = category_allowance_watts(ComponentType::Cooler)
    {
        estimates.push(PowerComponentEstimate {
            component_id: &cpu.id,
            component_type: ComponentType::Cooler,
            watts,
            basis: PowerValueBasis::ModelEstimate,
            source: "category_allowance",
        });
        allowance_total += u128::from(watts);
    }

    let subtotal = published_total + allowance_total;
    let total_required = required_watts(subtotal, safety_margin_percent)?;
    let recommended = components
        .iter()
        .find_map(|component| recommended_psu_watts(component));

    let build = |psu_watts: Option<u64>,
                 adequacy: PsuAdequacy,
                 reason: String,
                 code: &'static str,
                 missing: Vec<&'a str>,
                 estimates: Vec<PowerComponentEstimate<'a>>| PowerAssessment {
        psu_component_id: psu.map(|component| component.id.as_str()),
        psu_watts,
        adequacy,
        reason,
        code,
        method: POWER_METHOD_VERSION,
        safety_margin_percent,
        published_watts: published_total,
        allowance_watts: allowance_total,
        subtotal_watts: subtotal,
        safety_margin_watts: margin_watts(subtotal, safety_margin_percent),
        required_watts: total_required,
        gpu_recommended_psu_watts: recommended,
        power_data_complete: missing.is_empty(),
        missing_component_ids: missing,
        estimates,
    };
    let unknown = |reason: &str,
                   code: &'static str,
                   missing: Vec<&'a str>,
                   estimates: Vec<PowerComponentEstimate<'a>>| {
        build(
            None,
            PsuAdequacy::Unknown,
            reason.to_owned(),
            code,
            missing,
            estimates,
        )
    };

    let Some(psu_component) = psu else {
        return Ok(unknown("missing psu", "missing_psu", missing, estimates));
    };
    if psu_component.component_type != ComponentType::Psu {
        return Ok(unknown(
            "unexpected component type for psu check",
            "unexpected_component_type",
            missing,
            estimates,
        ));
    }
    let wattage = psu_wattage(psu_component);
    let psu_watts = match wattage {
        PsuWattage::Absent => {
            return Ok(unknown(
                "insufficient data for psu wattage",
                "missing_psu_wattage",
                missing,
                estimates,
            ));
        }
        PsuWattage::Unparseable => {
            return Ok(unknown(
                "unparseable psu wattage",
                "invalid_psu_wattage",
                missing,
                estimates,
            ));
        }
        PsuWattage::Watts(watts) => watts,
    };

    let adequacy = classify_adequacy(wattage, total_required, recommended, !missing.is_empty());
    let (reason, code) = match adequacy {
        PsuAdequacy::Insufficient if u128::from(psu_watts) >= total_required => (
            format!(
                "psu wattage {psu_watts} W is below the {} W the graphics card maker asks for",
                recommended.unwrap_or_default()
            ),
            "psu_below_gpu_recommendation",
        ),
        PsuAdequacy::Insufficient => {
            let qualifier = if missing.is_empty() {
                ""
            } else {
                "lower-bound "
            };
            (
                format!(
                    "psu wattage {psu_watts} W is below the {qualifier}required {total_required} W \
                     ({subtotal} W estimate + {safety_margin_percent}% headroom)"
                ),
                "psu_wattage_insufficient",
            )
        }
        PsuAdequacy::Unknown => (
            format!(
                "insufficient published power data for: {}; the PSU cannot be confirmed",
                missing.join(", ")
            ),
            "missing_power_data",
        ),
        PsuAdequacy::AdequateByModel | PsuAdequacy::Confirmed => (
            format!(
                "psu wattage {psu_watts} W meets the required {total_required} W \
                 ({subtotal} W estimate + {safety_margin_percent}% headroom)"
            ),
            "psu_wattage_sufficient",
        ),
    };
    Ok(build(
        Some(psu_watts),
        adequacy,
        reason,
        code,
        missing,
        estimates,
    ))
}
