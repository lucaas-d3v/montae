//! `POST /api/v1/mount/check`: avalia as peças escolhidas à mão.

use axum::http::{HeaderMap, header};
use serde::{Deserialize, Serialize};

use super::errors::ApiError;
use super::validation::is_json_content_type;
use crate::catalog::Catalog;
use crate::domain::compat::RuleCheck;
use crate::domain::component::{CpuSupport, UnverifiedGpuLength};
use crate::domain::enums::{CompatStatus, ComponentType};
use crate::domain::power::PowerAssessment;
use crate::mounting::bench::{BenchError, assess};

/// Uma peça por categoria da bancada.
const MAX_COMPONENTS: usize = 8;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckRequest {
    component_ids: Vec<String>,
}

#[derive(Serialize)]
struct CheckResponse<'a> {
    compatibility: Option<CompatStatus>,
    compatibility_checks: Vec<RuleCheck>,
    cpu_support: Option<&'a CpuSupport>,
    gpu_length_unverified: Option<UnverifiedGpuLength>,
    missing_component_types: Vec<ComponentType>,
    psu_assessment: Option<PowerAssessment<'a>>,
    spec_conflict_component_ids: Vec<&'a str>,
}

pub fn check(catalog: &Catalog, headers: &HeaderMap, body: &[u8]) -> Result<Vec<u8>, ApiError> {
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| is_json_content_type(&String::from_utf8_lossy(value.as_bytes())));
    if !is_json {
        return Err(ApiError::validation(
            "O corpo precisa ser JSON, com Content-Type application/json.".to_owned(),
        ));
    }
    let request: CheckRequest =
        serde_json::from_slice(body).map_err(|error| ApiError::validation(error.to_string()))?;
    if request.component_ids.is_empty() || request.component_ids.len() > MAX_COMPONENTS {
        return Err(ApiError::validation(format!(
            "component_ids precisa ter de 1 a {MAX_COMPONENTS} itens."
        )));
    }
    let assessment = assess(catalog, &request.component_ids).map_err(|error| {
        ApiError::validation(match error {
            BenchError::UnknownComponent(id) => format!("Componente fora do catálogo: {id}."),
            BenchError::DuplicateType(component_type) => format!(
                "Só uma peça por categoria: {} apareceu mais de uma vez.",
                component_type.as_str()
            ),
            BenchError::UnsupportedType(id) => {
                format!("A categoria do componente não faz parte de uma montagem: {id}.")
            }
        })
    })?;
    Ok(serde_json::to_vec(&CheckResponse {
        compatibility: assessment.compatibility,
        compatibility_checks: assessment.checks,
        cpu_support: assessment.cpu_support,
        gpu_length_unverified: assessment.gpu_length_unverified,
        missing_component_types: assessment.missing_component_types,
        psu_assessment: assessment.psu_assessment,
        spec_conflict_component_ids: assessment.spec_conflict_component_ids,
    })
    .expect("a resposta é sempre serializável"))
}
