//! Validação de `POST /api/v1/mount/recommend`.
//!
//! Reproduz os erros de FastAPI/Pydantic que o contrato expõe em `details` de `VALIDATION_ERROR`:
//! tipos, `loc`, mensagens, `input` ecoado e a ordem (query antes do corpo; campos na ordem do modelo
//! e depois campos desconhecidos).

use axum::http::{HeaderMap, header};

use super::errors::ApiError;
use crate::domain::enums::{Currency, Usage};
use crate::domain::mount::MountRequest;
use crate::mounting::generator::MountOptionError;
use crate::py::json::{JsonError, PyValue, dumps, loads_bytes};
use crate::py::text::{bytes_repr, is_blank, parse_query};

const MAX_INT_STRING_LEN: usize = 4_300;
const MAX_PAGE_SIZE: u64 = 100;
const DEFAULT_PAGE_SIZE: u64 = 20;

/// Parâmetros de paginação de `configs` e `review_candidates`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pagination {
    pub config_page: PageNumber,
    pub config_page_size: u64,
    pub review_page: PageNumber,
    pub review_page_size: u64,
}

/// Número de página positivo e de tamanho arbitrário, como o contrato aceita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageNumber(String);

impl PageNumber {
    pub fn as_decimal(&self) -> &str {
        &self.0
    }

    /// `None` para páginas além de `u64`, necessariamente depois do fim de qualquer lista.
    pub fn as_u64(&self) -> Option<u64> {
        self.0.parse().ok()
    }
}

/// Inteiro em decimal normalizado.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BigDecimal {
    negative: bool,
    digits: String,
}

impl BigDecimal {
    fn ge(&self, minimum: u64) -> bool {
        !self.negative && self.compare_abs(minimum) != std::cmp::Ordering::Less
    }

    fn le(&self, maximum: u64) -> bool {
        self.negative || self.compare_abs(maximum) != std::cmp::Ordering::Greater
    }

    fn compare_abs(&self, other: u64) -> std::cmp::Ordering {
        let other = other.to_string();
        self.digits
            .len()
            .cmp(&other.len())
            .then_with(|| self.digits.as_str().cmp(other.as_str()))
    }
}

/// Conversão de texto para inteiro do Pydantic em modo não estrito: espaços nas pontas, sinal,
/// `_` entre dígitos e parte decimal só de zeros.
fn parse_lax_int(value: &str) -> Option<BigDecimal> {
    let trimmed = value.trim();
    parse_int_text(trimmed).or_else(|| {
        let (integer, fraction) = trimmed.split_once('.')?;
        (!fraction.is_empty() && fraction.chars().all(|c| c == '0'))
            .then(|| parse_int_text(integer.trim()))
            .flatten()
    })
}

fn parse_int_text(value: &str) -> Option<BigDecimal> {
    let (negative, unsigned) = match value.as_bytes().first()? {
        b'-' => (true, &value[1..]),
        b'+' => (false, &value[1..]),
        _ => (false, value),
    };
    let bytes = unsigned.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_digit() || !bytes[bytes.len() - 1].is_ascii_digit() {
        return None;
    }
    let mut digits = String::with_capacity(bytes.len());
    let mut previous_underscore = false;
    for &byte in bytes {
        match byte {
            b'_' if previous_underscore => return None,
            b'_' => previous_underscore = true,
            b'0'..=b'9' => {
                previous_underscore = false;
                digits.push(char::from(byte));
            }
            _ => return None,
        }
    }
    let significant = digits.trim_start_matches('0');
    let digits = if significant.is_empty() {
        "0".to_owned()
    } else {
        significant.to_owned()
    };
    Some(BigDecimal {
        negative: negative && digits != "0",
        digits,
    })
}

fn loc(section: &'static str, path: &[PyValue]) -> PyValue {
    let mut items = vec![PyValue::str(section)];
    items.extend_from_slice(path);
    PyValue::Array(items)
}

fn error(type_: &str, location: PyValue, message: &str, input: PyValue) -> PyValue {
    PyValue::object([
        ("type", PyValue::str(type_)),
        ("loc", location),
        ("msg", PyValue::str(message)),
        ("input", input),
    ])
}

fn error_with_ctx(
    type_: &str,
    location: PyValue,
    message: &str,
    input: PyValue,
    ctx: PyValue,
) -> PyValue {
    let mut base = error(type_, location, message, input);
    if let PyValue::Object(fields) = &mut base {
        fields.push(("ctx".to_owned(), ctx));
    }
    base
}

/// Um parâmetro inteiro de query, com `ge` e `le`.
fn query_int(
    params: &[(String, String)],
    name: &'static str,
    default: u64,
    maximum: Option<u64>,
    errors: &mut Vec<PyValue>,
) -> BigDecimal {
    let fallback = BigDecimal {
        negative: false,
        digits: default.to_string(),
    };
    // Parâmetros repetidos: vale a última ocorrência.
    let Some((_, raw)) = params.iter().rev().find(|(key, _)| key == name) else {
        return fallback;
    };
    let location = loc("query", &[PyValue::str(name)]);
    let input = PyValue::str(raw.as_str());
    if raw.len() > MAX_INT_STRING_LEN {
        errors.push(error(
            "int_parsing_size",
            location,
            "Unable to parse input string as an integer, exceeded maximum size",
            input,
        ));
        return fallback;
    }
    let Some(parsed) = parse_lax_int(raw) else {
        errors.push(error(
            "int_parsing",
            location,
            "Input should be a valid integer, unable to parse string as an integer",
            input,
        ));
        return fallback;
    };
    if !parsed.ge(1) {
        errors.push(error_with_ctx(
            "greater_than_equal",
            location,
            "Input should be greater than or equal to 1",
            input,
            PyValue::object([("ge", PyValue::int(1))]),
        ));
        return fallback;
    }
    if let Some(maximum) = maximum
        && !parsed.le(maximum)
    {
        errors.push(error_with_ctx(
            "less_than_equal",
            location,
            &format!("Input should be less than or equal to {maximum}"),
            input,
            PyValue::object([("le", PyValue::int(maximum))]),
        ));
        return fallback;
    }
    parsed
}

fn validate_query(query: &str, errors: &mut Vec<PyValue>) -> Pagination {
    let params = parse_query(query);
    let size = |value: BigDecimal| {
        value
            .digits
            .parse::<u64>()
            .expect("o tamanho de página já foi limitado a 100")
    };
    let config_page = query_int(&params, "config_page", 1, None, errors);
    let config_page_size = query_int(
        &params,
        "config_page_size",
        DEFAULT_PAGE_SIZE,
        Some(MAX_PAGE_SIZE),
        errors,
    );
    let review_page = query_int(&params, "review_page", 1, None, errors);
    let review_page_size = query_int(
        &params,
        "review_page_size",
        DEFAULT_PAGE_SIZE,
        Some(MAX_PAGE_SIZE),
        errors,
    );
    Pagination {
        config_page: PageNumber(config_page.digits),
        config_page_size: size(config_page_size),
        review_page: PageNumber(review_page.digits),
        review_page_size: size(review_page_size),
    }
}

/// O corpo já decodificado, ou os bytes crus quando o `Content-Type` não é JSON.
enum BodyInput {
    Missing,
    Bytes(Vec<u8>),
    Json(PyValue),
}

/// `application/json` ou `application/*+json`, com o parser de `email.message` usado pelo FastAPI.
pub(super) fn is_json_content_type(value: &str) -> bool {
    let media_type = value.split(';').next().unwrap_or_default();
    let media_type = crate::py::text::strip(media_type).to_ascii_lowercase();
    let mut parts = media_type.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("application"), Some(subtype), None) => {
            subtype == "json" || subtype.ends_with("+json")
        }
        _ => false,
    }
}

fn read_body(headers: &HeaderMap, body: &[u8]) -> Result<BodyInput, ApiError> {
    if body.is_empty() {
        return Ok(BodyInput::Missing);
    }
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| is_json_content_type(&String::from_utf8_lossy(value.as_bytes())));
    if !is_json {
        return Ok(BodyInput::Bytes(body.to_vec()));
    }
    match loads_bytes(body) {
        Ok(value) => Ok(BodyInput::Json(value)),
        Err(JsonError::Decode { message, pos }) => {
            let details = error_with_ctx(
                "json_invalid",
                loc("body", &[PyValue::int(pos)]),
                "JSON decode error",
                PyValue::Object(Vec::new()),
                PyValue::object([("error", PyValue::str(message))]),
            );
            Err(ApiError::validation(dumps(&PyValue::Array(vec![details]))))
        }
        Err(JsonError::Other) => Err(ApiError::body_parse_failed()),
    }
}

fn validate_budget(value: Option<&PyValue>, input: &PyValue, errors: &mut Vec<PyValue>) -> u128 {
    let location = loc("body", &[PyValue::str("budget_cents")]);
    match value {
        None => errors.push(error("missing", location, "Field required", input.clone())),
        Some(PyValue::Int(digits)) if digits.starts_with('-') => errors.push(error_with_ctx(
            "greater_than_equal",
            location,
            "Input should be greater than or equal to 0",
            PyValue::Int(digits.clone()),
            PyValue::object([("ge", PyValue::int(0))]),
        )),
        Some(PyValue::Int(digits)) => return digits.parse().unwrap_or(u128::MAX),
        Some(other) => errors.push(error(
            "int_type",
            location,
            "Input should be a valid integer",
            other.clone(),
        )),
    }
    0
}

fn validate_currency(value: Option<&PyValue>, errors: &mut Vec<PyValue>) -> Currency {
    const EXPECTED: &str = "'BRL', 'USD' or 'EUR'";
    let Some(value) = value else {
        return Currency::Brl;
    };
    if let PyValue::Str(text) = value
        && let Some(currency) = Currency::parse(text)
    {
        return currency;
    }
    errors.push(error_with_ctx(
        "enum",
        loc("body", &[PyValue::str("currency")]),
        "Input should be 'BRL', 'USD' or 'EUR'",
        value.clone(),
        PyValue::object([("expected", PyValue::str(EXPECTED))]),
    ));
    Currency::Brl
}

fn validate_usage(value: Option<&PyValue>, errors: &mut Vec<PyValue>) -> Usage {
    let Some(value) = value else {
        return Usage::Games;
    };
    if let PyValue::Str(text) = value
        && let Some(usage) = Usage::parse(text)
    {
        return usage;
    }
    errors.push(error_with_ctx(
        "enum",
        loc("body", &[PyValue::str("usage")]),
        "Input should be 'games' or 'work'",
        value.clone(),
        PyValue::object([("expected", PyValue::str("'games' or 'work'"))]),
    ));
    Usage::Games
}

fn validate_existing(
    value: Option<&PyValue>,
    field: &'static str,
    errors: &mut Vec<PyValue>,
) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let PyValue::Array(items) = value else {
        errors.push(error(
            "list_type",
            loc("body", &[PyValue::str(field)]),
            "Input should be a valid list",
            value.clone(),
        ));
        return Vec::new();
    };
    let mut ids = Vec::with_capacity(items.len());
    let mut item_errors = false;
    for (index, item) in items.iter().enumerate() {
        if let PyValue::Str(text) = item {
            ids.push(text.clone());
        } else {
            item_errors = true;
            errors.push(error(
                "string_type",
                loc("body", &[PyValue::str(field), PyValue::int(index)]),
                "Input should be a valid string",
                item.clone(),
            ));
        }
    }
    if !item_errors && ids.iter().any(|id| is_blank(id)) {
        let message = format!("{field} ids must be non-empty strings");
        errors.push(error_with_ctx(
            "value_error",
            loc("body", &[PyValue::str(field)]),
            &format!("Value error, {message}"),
            value.clone(),
            PyValue::object([("error", PyValue::str(&message))]),
        ));
    }
    ids
}

/// Peças fixadas que o catálogo ou o motor não aceitam, no mesmo formato dos outros erros de campo.
pub fn existing_parts_error(
    error_kind: &MountOptionError,
    must_use_existing: &[String],
    owned_component_ids: &[String],
) -> ApiError {
    fn item(field: &'static str, index: usize, id: &str, message: &str) -> PyValue {
        error(
            "value_error",
            loc("body", &[PyValue::str(field), PyValue::int(index)]),
            message,
            PyValue::str(id),
        )
    }
    fn position(ids: &[String], id: &str) -> usize {
        ids.iter().position(|other| other == id).unwrap_or(0)
    }
    const MUST: &str = "must_use_existing";
    const OWNED: &str = "owned_component_ids";
    let more_than_one = |ids: &[String], same: &[String]| -> Vec<PyValue> {
        same.iter()
            .skip(1)
            .map(|id| {
                item(
                    MUST,
                    position(ids, id),
                    id,
                    "Só é possível usar uma peça por categoria.",
                )
            })
            .collect()
    };
    let errors: Vec<PyValue> = match error_kind {
        MountOptionError::UnknownIds(unknown) => unknown
            .iter()
            .map(|(index, id)| item(MUST, *index, id, "Peça não encontrada no catálogo."))
            .collect(),
        MountOptionError::DuplicateIds(duplicates) => duplicates
            .iter()
            .map(|(index, id)| item(MUST, *index, id, "Peça repetida."))
            .collect(),
        MountOptionError::MoreThanOne { ids: same, .. } => more_than_one(must_use_existing, same),
        MountOptionError::NotABuildPart(id) => vec![item(
            MUST,
            position(must_use_existing, id),
            id,
            "Esta peça não faz parte de uma montagem.",
        )],
        MountOptionError::OwnedUnknownIds(unknown) => unknown
            .iter()
            .map(|(index, id)| item(OWNED, *index, id, "Peça não encontrada no catálogo."))
            .collect(),
        MountOptionError::OwnedDuplicateIds(duplicates) => duplicates
            .iter()
            .map(|(index, id)| item(OWNED, *index, id, "Peça repetida."))
            .collect(),
        MountOptionError::OwnedMoreThanOne { ids: same, .. } => same
            .iter()
            .skip(1)
            .map(|id| {
                item(
                    OWNED,
                    position(owned_component_ids, id),
                    id,
                    "Só é possível usar uma peça por categoria.",
                )
            })
            .collect(),
        MountOptionError::OwnedNotABuildPart(id) => vec![item(
            OWNED,
            position(owned_component_ids, id),
            id,
            "Esta peça não faz parte de uma montagem.",
        )],
        MountOptionError::InBothLists(both) => both
            .iter()
            .map(|(index, id)| {
                item(
                    OWNED,
                    *index,
                    id,
                    "A mesma peça não pode estar nas duas listas.",
                )
            })
            .collect(),
        MountOptionError::ConflictingPins { ids, .. } => ids
            .iter()
            .skip(1)
            .map(|id| {
                item(
                    OWNED,
                    position(owned_component_ids, id),
                    id,
                    "Só é possível usar uma peça por categoria.",
                )
            })
            .collect(),
    };
    ApiError::validation(dumps(&PyValue::Array(errors)))
}

fn validate_bool(
    value: Option<&PyValue>,
    field: &str,
    default: bool,
    errors: &mut Vec<PyValue>,
) -> bool {
    match value {
        None => default,
        Some(PyValue::Bool(flag)) => *flag,
        Some(other) => {
            errors.push(error(
                "bool_type",
                loc("body", &[PyValue::str(field)]),
                "Input should be a valid boolean",
                other.clone(),
            ));
            default
        }
    }
}

fn validate_body(input: &BodyInput, errors: &mut Vec<PyValue>) -> MountRequest {
    const KNOWN: [&str; 8] = [
        "budget_cents",
        "currency",
        "must_use_existing",
        "owned_component_ids",
        "pay_with_pix",
        "prefer_lower_price",
        "store_sold_only",
        "usage",
    ];
    let not_an_object = |value: PyValue, errors: &mut Vec<PyValue>| {
        errors.push(error(
            "model_attributes_type",
            loc("body", &[]),
            "Input should be a valid dictionary or object to extract fields from",
            value,
        ));
    };
    let value = match input {
        BodyInput::Missing => {
            errors.push(error(
                "missing",
                loc("body", &[]),
                "Field required",
                PyValue::Null,
            ));
            return MountRequest::new(0);
        }
        BodyInput::Bytes(bytes) => {
            not_an_object(PyValue::Str(bytes_repr(bytes)), errors);
            return MountRequest::new(0);
        }
        BodyInput::Json(value) => value,
    };
    let PyValue::Object(fields) = value else {
        not_an_object(value.clone(), errors);
        return MountRequest::new(0);
    };

    let budget_cents = validate_budget(value.get("budget_cents"), value, errors);
    let currency = validate_currency(value.get("currency"), errors);
    let must_use_existing =
        validate_existing(value.get("must_use_existing"), "must_use_existing", errors);
    let owned_component_ids = validate_existing(
        value.get("owned_component_ids"),
        "owned_component_ids",
        errors,
    );
    let pay_with_pix = validate_bool(value.get("pay_with_pix"), "pay_with_pix", false, errors);
    let prefer_lower_price = validate_bool(
        value.get("prefer_lower_price"),
        "prefer_lower_price",
        true,
        errors,
    );
    let store_sold_only = validate_bool(
        value.get("store_sold_only"),
        "store_sold_only",
        false,
        errors,
    );
    let usage = validate_usage(value.get("usage"), errors);
    for (name, item) in fields {
        if !KNOWN.contains(&name.as_str()) {
            errors.push(error(
                "extra_forbidden",
                loc("body", &[PyValue::str(name.as_str())]),
                "Extra inputs are not permitted",
                item.clone(),
            ));
        }
    }
    MountRequest {
        budget_cents,
        currency,
        must_use_existing,
        owned_component_ids,
        pay_with_pix,
        store_sold_only,
        prefer_lower_price,
        usage,
    }
}

/// Valida query e corpo. Um JSON inválido encerra a validação antes da query, como no FastAPI.
pub fn validate_recommend(
    query: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(MountRequest, Pagination), ApiError> {
    let body_input = read_body(headers, body)?;
    let mut errors = Vec::new();
    let pagination = validate_query(query, &mut errors);
    let request = validate_body(&body_input, &mut errors);
    if errors.is_empty() {
        Ok((request, pagination))
    } else {
        Err(ApiError::validation(dumps(&PyValue::Array(errors))))
    }
}
