//! `POST /api/v1/mount/check` avalia as peças escolhidas à mão, e `/mount/options` diz quais peças de uma
//! categoria combinam com elas.

use axum::http::{HeaderMap, header};
use serde::{Deserialize, Serialize};

use super::dto::BuildConfigOut;
use super::errors::ApiError;
use super::validation::is_json_content_type;
use crate::catalog::Catalog;
use crate::domain::compat::RuleCheck;
use crate::domain::component::{CpuSupport, UnverifiedGpuLength};
use crate::domain::enums::{CompatStatus, ComponentType};
use crate::domain::mount::Buying;
use crate::domain::power::PowerAssessment;
use crate::mounting::bench::{BenchError, assess, exact_build, options as part_options};
use crate::py::datetime::now_utc_micros;

/// Uma peça por categoria da bancada.
const MAX_COMPONENTS: usize = 8;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckRequest {
    component_ids: Vec<String>,
    /// Quais das peças escolhidas a pessoa já tem: ficam fora do total de `config`.
    #[serde(default)]
    owned_component_ids: Vec<String>,
    /// O total de `config` pelo preço no PIX.
    #[serde(default)]
    pay_with_pix: bool,
    /// O total de `config` só com ofertas da própria loja.
    #[serde(default)]
    store_sold_only: bool,
}

#[derive(Serialize)]
struct CheckResponse<'a> {
    compatibility: Option<CompatStatus>,
    compatibility_checks: Vec<RuleCheck>,
    /// A montagem completa, no formato de `recommend`; `null` se falta peça ou há incompatibilidade.
    config: Option<BuildConfigOut<'a>>,
    cpu_support: Option<&'a CpuSupport>,
    gpu_length_unverified: Option<UnverifiedGpuLength>,
    gpu_outpaces_cpu: bool,
    missing_component_types: Vec<ComponentType>,
    psu_assessment: Option<PowerAssessment<'a>>,
    spec_conflict_component_ids: Vec<&'a str>,
}

/// O corpo JSON do pedido, com erro no formato do contrato.
fn parse_body<'b, T: Deserialize<'b>>(headers: &HeaderMap, body: &'b [u8]) -> Result<T, ApiError> {
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| is_json_content_type(&String::from_utf8_lossy(value.as_bytes())));
    if !is_json {
        return Err(ApiError::validation(
            "O corpo precisa ser JSON, com Content-Type application/json.".to_owned(),
        ));
    }
    serde_json::from_slice(body).map_err(|error| ApiError::validation(error.to_string()))
}

fn bench_error(error: BenchError) -> ApiError {
    ApiError::validation(match error {
        BenchError::UnknownComponent(id) => format!("Componente fora do catálogo: {id}."),
        BenchError::DuplicateType(component_type) => format!(
            "Só uma peça por categoria: {} apareceu mais de uma vez.",
            component_type.as_str()
        ),
        BenchError::UnsupportedType(id) => {
            format!("A categoria do componente não faz parte de uma montagem: {id}.")
        }
        BenchError::OwnedNotChosen(id) => {
            format!("owned_component_ids só aceita peças de component_ids: {id}.")
        }
    })
}

pub fn check(catalog: &Catalog, headers: &HeaderMap, body: &[u8]) -> Result<Vec<u8>, ApiError> {
    let request: CheckRequest = parse_body(headers, body)?;
    if request.component_ids.is_empty() || request.component_ids.len() > MAX_COMPONENTS {
        return Err(ApiError::validation(format!(
            "component_ids precisa ter de 1 a {MAX_COMPONENTS} itens."
        )));
    }
    let assessment = assess(catalog, &request.component_ids).map_err(bench_error)?;
    let config = exact_build(
        catalog,
        &request.component_ids,
        &request.owned_component_ids,
        Buying {
            pay_with_pix: request.pay_with_pix,
            store_sold_only: request.store_sold_only,
        },
        now_utc_micros(),
    )
    .map_err(bench_error)?;
    Ok(serde_json::to_vec(&CheckResponse {
        compatibility: assessment.compatibility,
        compatibility_checks: assessment.checks,
        config: config.as_ref().map(BuildConfigOut::from),
        cpu_support: assessment.cpu_support,
        gpu_length_unverified: assessment.gpu_length_unverified,
        gpu_outpaces_cpu: assessment.gpu_outpaces_cpu,
        missing_component_types: assessment.missing_component_types,
        psu_assessment: assessment.psu_assessment,
        spec_conflict_component_ids: assessment.spec_conflict_component_ids,
    })
    .expect("a resposta é sempre serializável"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionsRequest {
    component_ids: Vec<String>,
    component_type: String,
}

#[derive(Serialize)]
struct OptionOut<'a> {
    component_id: &'a str,
    fit: Option<CompatStatus>,
    missing_component_types: Vec<ComponentType>,
    problems: Vec<RuleCheck>,
}

#[derive(Serialize)]
struct OptionsResponse<'a> {
    component_type: ComponentType,
    options: Vec<OptionOut<'a>>,
}

pub fn options(catalog: &Catalog, headers: &HeaderMap, body: &[u8]) -> Result<Vec<u8>, ApiError> {
    let request: OptionsRequest = parse_body(headers, body)?;
    if request.component_ids.len() > MAX_COMPONENTS {
        return Err(ApiError::validation(format!(
            "component_ids aceita até {MAX_COMPONENTS} itens."
        )));
    }
    let component_type = ComponentType::parse(&request.component_type)
        .filter(|component_type| *component_type != ComponentType::Other)
        .ok_or_else(|| {
            ApiError::validation(format!(
                "component_type não é uma categoria de montagem: {}.",
                request.component_type
            ))
        })?;
    let options =
        part_options(catalog, &request.component_ids, component_type).map_err(bench_error)?;
    Ok(serde_json::to_vec(&OptionsResponse {
        component_type,
        options: options
            .into_iter()
            .map(|option| OptionOut {
                component_id: option.component_id,
                fit: option.fit,
                missing_component_types: option.missing_component_types,
                problems: option.problems,
            })
            .collect(),
    })
    .expect("a resposta é sempre serializável"))
}
