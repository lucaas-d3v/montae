use serde::Serialize;

use super::enums::{ComponentType, PowerValueBasis, PsuAdequacy};

/// Versão da metodologia de potência. Deve mudar quando allowances, margem ou comparação mudarem.
pub const POWER_METHOD_VERSION: &str = "psu-v2";

/// Margem de segurança sobre a carga estimada: uma regra de planejamento, não uma medição.
pub const SAFETY_MARGIN_PERCENT: u32 = 30;

/// Allowance do restante do sistema; é uma estimativa de modelo, nunca uma especificação do produto.
/// CPU e GPU não têm padrão: um consumo desconhecido mantém a avaliação incompleta.
pub const fn category_allowance_watts(component_type: ComponentType) -> Option<u64> {
    match component_type {
        ComponentType::Motherboard => Some(30),
        ComponentType::Ram
        | ComponentType::Storage
        | ComponentType::Cooler
        | ComponentType::Case
        | ComponentType::Other => Some(5),
        ComponentType::Cpu | ComponentType::Gpu | ComponentType::Psu => None,
    }
}

/// Margem arredondada para cima.
pub fn margin_watts(subtotal_watts: u128, safety_margin_percent: u32) -> u128 {
    (subtotal_watts * u128::from(safety_margin_percent)).div_ceil(100)
}

/// Carga estimada mais a margem. Margens acima de 1000% são rejeitadas.
pub fn required_watts(subtotal_watts: u128, safety_margin_percent: u32) -> Result<u128, String> {
    if safety_margin_percent > 1000 {
        return Err("safety_margin_percent must not exceed 1000".to_owned());
    }
    Ok(subtotal_watts + margin_watts(subtotal_watts, safety_margin_percent))
}

/// Potência atribuída a um componente selecionado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PowerComponentEstimate<'a> {
    pub component_id: &'a str,
    pub component_type: ComponentType,
    pub watts: u64,
    pub basis: PowerValueBasis,
    pub source: &'static str,
}

/// Avaliação da fonte para uma montagem. Quando `power_data_complete` é falso, `required_watts` é um
/// limite inferior, porque há CPU/GPU sem valor publicado em `missing_component_ids`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PowerAssessment<'a> {
    pub psu_component_id: Option<&'a str>,
    pub psu_watts: Option<u64>,
    pub adequacy: PsuAdequacy,
    pub reason: String,
    pub code: &'static str,
    pub method: &'static str,
    pub safety_margin_percent: u32,
    pub published_watts: u128,
    pub allowance_watts: u128,
    pub subtotal_watts: u128,
    pub safety_margin_watts: u128,
    pub required_watts: u128,
    /// Potência mínima de fonte que o fabricante da placa de vídeo pede, quando publicada.
    pub gpu_recommended_psu_watts: Option<u64>,
    pub power_data_complete: bool,
    pub missing_component_ids: Vec<&'a str>,
    pub estimates: Vec<PowerComponentEstimate<'a>>,
}
