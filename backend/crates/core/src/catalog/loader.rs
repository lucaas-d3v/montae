//! Carregador estrito do arquivo de catálogo versionado.

use std::collections::HashSet;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use super::{Catalog, CatalogParts};
use crate::domain::component::{Component, CpuSupport, IncludedCooler, Specs};
use crate::domain::enums::{
    CatalogState, ComponentType, CpuSupportStatus, Currency, OfferOrigin, Platform, SoldBy,
    SupportSource,
};
use crate::domain::kit::Kit;
use crate::domain::price::{MAX_PRICE_ID_LEN, PriceRecord, is_valid_price_id, parse_utc_micros};
use crate::py::datetime::{from_iso_format, is_canonical_date};
use crate::py::json::{JsonError, PyValue, loads_str};
use crate::py::text::{is_blank, str_repr};
use crate::py::url::scheme_and_netloc;

/// Versão escrita pelos arquivos atuais: cada preço tem `id` explícito.
pub const CURRENT_FORMAT_VERSION: u32 = 2;
/// Versão anterior, ainda aceita: os ids de preço são derivados de componente e loja.
pub const LEGACY_FORMAT_VERSION: u32 = 1;

const COMPONENT_KEYS: &[&str] = &[
    "id",
    "component_type",
    "name",
    "short_name",
    "brand",
    "platform",
    "socket",
    "specs",
    "notes",
    "spec_conflicts",
    "image_url",
    "image_source_url",
    "image_verified_at",
    "performance_tier",
    "performance_basis",
    "cpu_support",
    "included_cooler",
];
const KIT_KEYS: &[&str] = &[
    "id",
    "name",
    "component_ids",
    "risks",
    "risk_summary",
    "accepts",
];
const PAIR_KEYS: &[&str] = &["id", "pair_of"];
/// Final do id de preço de dois pentes: `/r/{id}` leva ao mesmo anúncio.
const PAIR_PRICE_SUFFIX: &str = "-x2";
const INCLUDED_COOLER_KEYS: &[&str] = &[
    "name",
    "height_mm",
    "source_url",
    "height_source_url",
    "checked_at",
];
const CPU_SUPPORT_KEYS: &[&str] = &[
    "cpu_id",
    "status",
    "min_bios",
    "bios_unlisted",
    "source",
    "source_url",
    "checked_at",
];
const PRICE_KEYS_V1: &[&str] = &[
    "component_id",
    "store",
    "price_cents",
    "pix_price_cents",
    "import_tax_cents",
    "currency",
    "url",
    "affiliate_url",
    "in_stock",
    "shipping_available",
    "shipping_note",
    "observed_at",
    "origin",
    "sold_by",
    "seller",
    "source",
    "note",
];
const PRICE_KEYS_V2: &[&str] = &[
    "id",
    "component_id",
    "store",
    "price_cents",
    "pix_price_cents",
    "import_tax_cents",
    "currency",
    "url",
    "affiliate_url",
    "in_stock",
    "shipping_available",
    "shipping_note",
    "observed_at",
    "origin",
    "sold_by",
    "seller",
    "source",
    "note",
];
const ROOT_KEYS: &[&str] = &[
    "format_version",
    "updated_at",
    "components",
    "kits",
    "prices",
];

/// O arquivo existe, mas não é confiável.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogLoadError(pub String);

impl fmt::Display for CatalogLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogLoadError {}

/// Distingue arquivo ausente de arquivo inválido.
#[derive(Debug)]
pub enum LoadOutcome {
    NotFound,
    Invalid(CatalogLoadError),
}

fn fail<T>(message: impl Into<String>) -> Result<T, CatalogLoadError> {
    Err(CatalogLoadError(message.into()))
}

type Object = [(String, PyValue)];

fn lookup<'a>(data: &'a Object, key: &str) -> Option<&'a PyValue> {
    data.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn require_mapping<'a>(value: &'a PyValue, context: &str) -> Result<&'a Object, CatalogLoadError> {
    match value {
        PyValue::Object(fields) => Ok(fields),
        _ => fail(format!("{context} must be an object")),
    }
}

fn reject_unknown_keys(
    data: &Object,
    allowed: &[&str],
    context: &str,
) -> Result<(), CatalogLoadError> {
    let mut unknown: Vec<&str> = data
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !allowed.contains(name))
        .collect();
    if unknown.is_empty() {
        return Ok(());
    }
    unknown.sort_unstable();
    fail(format!(
        "{context} has unknown key(s): {}",
        unknown.join(", ")
    ))
}

fn require_string(data: &Object, key: &str, context: &str) -> Result<String, CatalogLoadError> {
    match lookup(data, key) {
        None => fail(format!("{context}.{key} is required")),
        Some(PyValue::Str(value)) if !is_blank(value) => Ok(value.clone()),
        Some(_) => fail(format!("{context}.{key} must be a non-empty string")),
    }
}

fn optional_string(
    data: &Object,
    key: &str,
    context: &str,
) -> Result<Option<String>, CatalogLoadError> {
    match lookup(data, key) {
        None | Some(PyValue::Null) => Ok(None),
        Some(PyValue::Str(value)) if is_blank(value) => fail(format!(
            "{context}.{key} must not be blank; omit it when unknown"
        )),
        Some(PyValue::Str(value)) => Ok(Some(value.clone())),
        Some(_) => fail(format!("{context}.{key} must be a string or null")),
    }
}

fn optional_bool(
    data: &Object,
    key: &str,
    context: &str,
) -> Result<Option<bool>, CatalogLoadError> {
    match lookup(data, key) {
        None | Some(PyValue::Null) => Ok(None),
        Some(PyValue::Bool(value)) => Ok(Some(*value)),
        Some(_) => fail(format!("{context}.{key} must be a boolean or null")),
    }
}

fn validate_datetime(value: &str, context: &str) -> Result<(), CatalogLoadError> {
    if from_iso_format(&value.replace('Z', "+00:00")).is_none() {
        return fail(format!("{context} must be a valid ISO 8601 datetime"));
    }
    if parse_utc_micros(value).is_none() {
        return fail(format!("{context} must include a timezone offset"));
    }
    Ok(())
}

fn validate_url(value: Option<&str>, context: &str) -> Result<(), CatalogLoadError> {
    let Some(value) = value else { return Ok(()) };
    match scheme_and_netloc(value) {
        Some((scheme, netloc))
            if matches!(scheme.as_str(), "http" | "https") && !netloc.is_empty() =>
        {
            Ok(())
        }
        _ => fail(format!("{context} must be an absolute http(s) URL")),
    }
}

fn validate_image_url(value: &str, context: &str) -> Result<(), CatalogLoadError> {
    let valid = scheme_and_netloc(value).is_some_and(|(scheme, netloc)| {
        let is_remote = matches!(scheme.as_str(), "http" | "https") && !netloc.is_empty();
        let is_local_path = scheme.is_empty() && value.starts_with('/');
        is_remote || is_local_path
    });
    if valid {
        Ok(())
    } else {
        fail(format!(
            "{context} must be an absolute http(s) URL or a project path"
        ))
    }
}

fn allowed_values<T: Copy>(values: &[T], as_str: fn(T) -> &'static str) -> String {
    values
        .iter()
        .map(|value| as_str(*value))
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse_cpu_support(raw: &PyValue, context: &str) -> Result<CpuSupport, CatalogLoadError> {
    let data = require_mapping(raw, context)?;
    reject_unknown_keys(data, CPU_SUPPORT_KEYS, context)?;
    let cpu_id = require_string(data, "cpu_id", context)?;
    let status = require_string(data, "status", context)?;
    let Some(status) = CpuSupportStatus::parse(&status) else {
        return fail(format!(
            "{context}.status must be one of: {}",
            allowed_values(CpuSupportStatus::ALL, CpuSupportStatus::as_str)
        ));
    };
    let source = require_string(data, "source", context)?;
    let Some(source) = SupportSource::parse(&source) else {
        return fail(format!(
            "{context}.source must be one of: {}",
            allowed_values(SupportSource::ALL, SupportSource::as_str)
        ));
    };
    let min_bios = optional_string(data, "min_bios", context)?;
    let bios_unlisted = optional_bool(data, "bios_unlisted", context)?.unwrap_or(false);
    let source_url = require_string(data, "source_url", context)?;
    validate_url(Some(&source_url), &format!("{context}.source_url"))?;
    let checked_at = require_string(data, "checked_at", context)?;
    if !is_canonical_date(&checked_at) {
        return fail(format!(
            "{context}.checked_at must be an ISO 8601 date (YYYY-MM-DD)"
        ));
    }
    Ok(CpuSupport {
        cpu_id,
        status,
        min_bios,
        bios_unlisted,
        source,
        source_url,
        checked_at,
    })
}

fn parse_included_cooler(raw: &PyValue, context: &str) -> Result<IncludedCooler, CatalogLoadError> {
    let data = require_mapping(raw, context)?;
    reject_unknown_keys(data, INCLUDED_COOLER_KEYS, context)?;
    let name = require_string(data, "name", context)?;
    let height_mm = match lookup(data, "height_mm") {
        Some(PyValue::Int(digits)) => digits.parse::<u32>().ok(),
        _ => None,
    };
    let Some(height_mm) = height_mm else {
        return fail(format!("{context}.height_mm must be a positive integer"));
    };
    let source_url = require_string(data, "source_url", context)?;
    validate_url(Some(&source_url), &format!("{context}.source_url"))?;
    let height_source_url = require_string(data, "height_source_url", context)?;
    validate_url(
        Some(&height_source_url),
        &format!("{context}.height_source_url"),
    )?;
    let checked_at = require_string(data, "checked_at", context)?;
    if !is_canonical_date(&checked_at) {
        return fail(format!(
            "{context}.checked_at must be an ISO 8601 date (YYYY-MM-DD)"
        ));
    }
    Ok(IncludedCooler {
        name,
        height_mm,
        source_url,
        height_source_url,
        checked_at,
    })
}

fn parse_component(raw: &PyValue, context: &str) -> Result<Component, CatalogLoadError> {
    let data = require_mapping(raw, context)?;
    reject_unknown_keys(data, COMPONENT_KEYS, context)?;
    let id = require_string(data, "id", context)?;
    let component_type = require_string(data, "component_type", context)?;
    let Some(component_type) = ComponentType::parse(&component_type) else {
        return fail(format!(
            "{context}.component_type must be one of: {}",
            allowed_values(ComponentType::ALL, ComponentType::as_str)
        ));
    };
    let name = require_string(data, "name", context)?;
    let short_name = optional_string(data, "short_name", context)?;
    let brand = optional_string(data, "brand", context)?;
    let socket = optional_string(data, "socket", context)?;
    let notes = optional_string(data, "notes", context)?;
    let platform = match lookup(data, "platform") {
        None => Platform::Unknown,
        Some(PyValue::Str(value)) => match Platform::parse(value) {
            Some(platform) => platform,
            None => {
                return fail(format!(
                    "{context}.platform must be one of: {}",
                    allowed_values(Platform::ALL, Platform::as_str)
                ));
            }
        },
        Some(_) => return fail(format!("{context}.platform must be a string")),
    };

    let specs: Specs = match lookup(data, "specs") {
        None => Specs::default(),
        Some(PyValue::Object(fields)) => {
            let mut entries = Vec::with_capacity(fields.len());
            for (key, value) in fields {
                if is_blank(key) {
                    return fail(format!("{context}.specs keys must be non-empty strings"));
                }
                let PyValue::Str(value) = value else {
                    return fail(format!(
                        "{context}.specs[{}] must be a string",
                        str_repr(key)
                    ));
                };
                entries.push((key.clone(), value.clone()));
            }
            entries.into_iter().collect()
        }
        Some(_) => return fail(format!("{context}.specs must be an object")),
    };

    let spec_conflicts = match lookup(data, "spec_conflicts") {
        None => Vec::new(),
        Some(PyValue::Array(items)) => {
            let mut conflicts = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                match item {
                    PyValue::Str(value) if !is_blank(value) => conflicts.push(value.clone()),
                    _ => {
                        return fail(format!(
                            "{context}.spec_conflicts[{index}] must be a non-empty string"
                        ));
                    }
                }
            }
            conflicts
        }
        Some(_) => return fail(format!("{context}.spec_conflicts must be an array")),
    };

    let image_url = optional_string(data, "image_url", context)?;
    if let Some(value) = &image_url {
        validate_image_url(value, &format!("{context}.image_url"))?;
    }
    let image_source_url = optional_string(data, "image_source_url", context)?;
    validate_url(
        image_source_url.as_deref(),
        &format!("{context}.image_source_url"),
    )?;
    let image_verified_at = optional_string(data, "image_verified_at", context)?;
    if let Some(value) = &image_verified_at
        && !is_canonical_date(value)
    {
        return fail(format!(
            "{context}.image_verified_at must be an ISO 8601 date (YYYY-MM-DD)"
        ));
    }

    let performance_tier = match lookup(data, "performance_tier") {
        None | Some(PyValue::Null) => None,
        Some(PyValue::Int(digits)) => match digits.parse::<u8>() {
            Ok(value) => Some(value),
            Err(_) => return fail(format!("{context}.performance_tier is out of range")),
        },
        Some(_) => return fail(format!("{context}.performance_tier must be an integer")),
    };
    let performance_basis = optional_string(data, "performance_basis", context)?;

    let cpu_support = match lookup(data, "cpu_support") {
        None => Vec::new(),
        Some(PyValue::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                parse_cpu_support(item, &format!("{context}.cpu_support[{index}]"))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return fail(format!("{context}.cpu_support must be an array")),
    };
    let included_cooler = match lookup(data, "included_cooler") {
        None | Some(PyValue::Null) => None,
        Some(item) => Some(parse_included_cooler(
            item,
            &format!("{context}.included_cooler"),
        )?),
    };

    let component = Component {
        id,
        component_type,
        name,
        short_name,
        brand,
        platform,
        socket,
        specs,
        notes,
        spec_conflicts,
        image_url,
        image_source_url,
        image_verified_at,
        performance_tier,
        performance_basis,
        cpu_support,
        included_cooler,
        pair_of: None,
    };
    if let Err(error) = component.validate() {
        return fail(format!("{context} is invalid: {error}"));
    }
    Ok(component)
}

/// Dois pentes do mesmo anúncio. O arquivo só diz de qual peça: ficha e preço vêm dela, então uma
/// atualização de preço vale para as duas sem nada a sincronizar.
fn parse_pair(
    data: &Object,
    components: &[Component],
    context: &str,
) -> Result<Component, CatalogLoadError> {
    reject_unknown_keys(data, PAIR_KEYS, context)?;
    let id = require_string(data, "id", context)?;
    let single_id = require_string(data, "pair_of", context)?;
    let Some(single) = components.iter().find(|other| other.id == single_id) else {
        return fail(format!(
            "{context}.pair_of must reference a component listed before it: {}",
            str_repr(&single_id)
        ));
    };
    Component::pair(id, single).map_err(|error| CatalogLoadError(format!("{context}: {error}")))
}

/// O preço de dois pentes é o dobro do de um, na mesma oferta. A importada fica de fora: o imposto da
/// compra dos dois juntos não é o dobro.
fn pair_prices(components: &[Component], prices: &[PriceRecord]) -> Vec<PriceRecord> {
    let mut pairs = Vec::new();
    for pair in components {
        let Some(single_id) = &pair.pair_of else {
            continue;
        };
        for price in prices {
            if price.component_id != *single_id || price.import_tax_cents.is_some() {
                continue;
            }
            let mut both = price.clone();
            both.id = format!("{}{PAIR_PRICE_SUFFIX}", price.id);
            both.component_id.clone_from(&pair.id);
            both.price_cents = price.price_cents.saturating_mul(2);
            both.pix_price_cents = price.pix_price_cents.map(|cents| cents.saturating_mul(2));
            both.note = Some("Preço de duas unidades do mesmo anúncio.".to_owned());
            pairs.push(both);
        }
    }
    pairs
}

fn parse_components(raw: &PyValue, path: &str) -> Result<Vec<Component>, CatalogLoadError> {
    let context = format!("{path}: components");
    let PyValue::Array(items) = raw else {
        return fail(format!("{context} must be an array"));
    };
    let mut components: Vec<Component> = Vec::with_capacity(items.len());
    let mut seen = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        let item_context = format!("{context}[{index}]");
        // A duplicidade é verificada antes das demais regras do item, como na validação original.
        if let PyValue::Object(fields) = item
            && (reject_unknown_keys(fields, COMPONENT_KEYS, &item_context).is_ok()
                || reject_unknown_keys(fields, PAIR_KEYS, &item_context).is_ok())
            && let Ok(id) = require_string(fields, "id", &item_context)
            && !seen.insert(id.clone())
        {
            return fail(format!(
                "{item_context}.id duplicates component id {}",
                str_repr(&id)
            ));
        }
        if let PyValue::Object(fields) = item
            && lookup(fields, "pair_of").is_some()
        {
            components.push(parse_pair(fields, &components, &item_context)?);
        } else {
            components.push(parse_component(item, &item_context)?);
        }
    }
    // Um id errado aqui viraria "desconhecido" em silêncio.
    for (index, component) in components.iter().enumerate() {
        for entry in &component.cpu_support {
            let is_cpu = components.iter().any(|other| {
                other.id == entry.cpu_id && other.component_type == ComponentType::Cpu
            });
            if !is_cpu {
                return fail(format!(
                    "{context}[{index}].cpu_support references unknown cpu {}",
                    str_repr(&entry.cpu_id)
                ));
            }
        }
    }
    Ok(components)
}

fn parse_kits(
    raw: &PyValue,
    components: &[Component],
    path: &str,
) -> Result<Vec<Kit>, CatalogLoadError> {
    let context = format!("{path}: kits");
    let PyValue::Array(items) = raw else {
        return fail(format!("{context} must be an array"));
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let context = format!("{context}[{index}]");
            let data = require_mapping(item, &context)?;
            reject_unknown_keys(data, KIT_KEYS, &context)?;
            let strings = |key: &str, required: bool| match lookup(data, key) {
                None if !required => Ok(Vec::new()),
                Some(PyValue::Array(items)) => items
                    .iter()
                    .map(|item| match item {
                        PyValue::Str(text) => Ok(text.clone()),
                        _ => fail(format!("{context}.{key} must contain strings")),
                    })
                    .collect(),
                _ => fail(format!("{context}.{key} must be an array")),
            };
            let kit = Kit {
                id: require_string(data, "id", &context)?,
                name: require_string(data, "name", &context)?,
                component_ids: strings("component_ids", true)?,
                risks: strings("risks", false)?,
                risk_summary: optional_string(data, "risk_summary", &context)?,
                accepts: strings("accepts", false)?,
            };
            kit.validate(components)
                .map_err(|error| CatalogLoadError(format!("{context}: {error}")))?;
            Ok(kit)
        })
        .collect()
}

fn parse_price(
    raw: &PyValue,
    known_ids: &HashSet<&str>,
    format_version: u32,
    context: &str,
) -> Result<PriceRecord, CatalogLoadError> {
    let data = require_mapping(raw, context)?;
    let keys = if format_version == LEGACY_FORMAT_VERSION {
        PRICE_KEYS_V1
    } else {
        PRICE_KEYS_V2
    };
    reject_unknown_keys(data, keys, context)?;
    let explicit_id = if format_version == LEGACY_FORMAT_VERSION {
        None
    } else {
        let id = require_string(data, "id", context)?;
        if !is_valid_price_id(&id) {
            return fail(format!(
                "{context}.id must use lowercase letters, digits and single hyphens, up to {MAX_PRICE_ID_LEN} characters"
            ));
        }
        Some(id)
    };

    let component_id = require_string(data, "component_id", context)?;
    if !known_ids.contains(component_id.as_str()) {
        return fail(format!(
            "{context}.component_id references unknown component {}",
            str_repr(&component_id)
        ));
    }
    let store = require_string(data, "store", context)?;
    let source = require_string(data, "source", context)?;
    let observed_at = require_string(data, "observed_at", context)?;
    validate_datetime(&observed_at, &format!("{context}.observed_at"))?;

    let price_cents = match lookup(data, "price_cents") {
        None => return fail(format!("{context}.price_cents is required")),
        Some(PyValue::Int(digits)) if digits.starts_with('-') => {
            return fail(format!("{context}.price_cents must not be negative"));
        }
        Some(PyValue::Int(digits)) => match digits.parse::<u64>() {
            Ok(value) => value,
            Err(_) => {
                return fail(format!("{context}.price_cents exceeds the supported range"));
            }
        },
        Some(_) => {
            return fail(format!(
                "{context}.price_cents must be an integer number of cents"
            ));
        }
    };
    let pix_price_cents = match lookup(data, "pix_price_cents") {
        None | Some(PyValue::Null) => None,
        Some(PyValue::Int(digits)) if digits.starts_with('-') => {
            return fail(format!("{context}.pix_price_cents must not be negative"));
        }
        Some(PyValue::Int(digits)) => match digits.parse::<u64>() {
            Ok(value) => Some(value),
            Err(_) => {
                return fail(format!(
                    "{context}.pix_price_cents exceeds the supported range"
                ));
            }
        },
        Some(_) => {
            return fail(format!(
                "{context}.pix_price_cents must be an integer number of cents or null"
            ));
        }
    };

    let import_tax_cents = match lookup(data, "import_tax_cents") {
        None | Some(PyValue::Null) => None,
        Some(PyValue::Int(digits)) => match digits.parse::<u64>() {
            Ok(value) => Some(value),
            Err(_) => {
                return fail(format!(
                    "{context}.import_tax_cents must be a non-negative number of cents"
                ));
            }
        },
        Some(_) => {
            return fail(format!(
                "{context}.import_tax_cents must be an integer number of cents or null"
            ));
        }
    };

    let currency = require_string(data, "currency", context)?;
    let Some(currency) = Currency::parse(&currency) else {
        return fail(format!(
            "{context}.currency must be one of: {}",
            allowed_values(Currency::ALL, Currency::as_str)
        ));
    };

    let url = optional_string(data, "url", context)?;
    let affiliate_url = optional_string(data, "affiliate_url", context)?;
    validate_url(url.as_deref(), &format!("{context}.url"))?;
    validate_url(
        affiliate_url.as_deref(),
        &format!("{context}.affiliate_url"),
    )?;
    let in_stock = optional_bool(data, "in_stock", context)?;
    let shipping_available = optional_bool(data, "shipping_available", context)?;
    let shipping_note = optional_string(data, "shipping_note", context)?;
    let note = optional_string(data, "note", context)?;
    let origin = match lookup(data, "origin") {
        None | Some(PyValue::Null) => None,
        Some(PyValue::Str(value)) => match OfferOrigin::parse(value) {
            Some(origin) => Some(origin),
            None => {
                return fail(format!(
                    "{context}.origin must be one of: {}",
                    allowed_values(OfferOrigin::ALL, OfferOrigin::as_str)
                ));
            }
        },
        Some(_) => return fail(format!("{context}.origin must be a string or null")),
    };

    let sold_by = match lookup(data, "sold_by") {
        None | Some(PyValue::Null) => None,
        Some(PyValue::Str(value)) => match SoldBy::parse(value) {
            Some(sold_by) => Some(sold_by),
            None => {
                return fail(format!(
                    "{context}.sold_by must be one of: {}",
                    allowed_values(SoldBy::ALL, SoldBy::as_str)
                ));
            }
        },
        Some(_) => return fail(format!("{context}.sold_by must be a string or null")),
    };

    let seller = optional_string(data, "seller", context)?;

    let mut record = PriceRecord::new(
        component_id,
        store,
        price_cents,
        currency,
        observed_at,
        source,
    );
    if let Some(id) = explicit_id {
        record.id = id;
    }
    record.url = url;
    record.affiliate_url = affiliate_url;
    record.in_stock = in_stock;
    record.shipping_available = shipping_available;
    record.shipping_note = shipping_note;
    record.note = note;
    record.origin = origin;
    record.sold_by = sold_by;
    record.seller = seller;
    record.pix_price_cents = pix_price_cents;
    record.import_tax_cents = import_tax_cents;
    if let Err(error) = record.validate() {
        return fail(format!("{context} is invalid: {error}"));
    }
    Ok(record)
}

fn parse_prices(
    raw: &PyValue,
    components: &[Component],
    kits: &[Kit],
    format_version: u32,
    path: &str,
) -> Result<Vec<PriceRecord>, CatalogLoadError> {
    let context = format!("{path}: prices");
    let PyValue::Array(items) = raw else {
        return fail(format!("{context} must be an array"));
    };
    let known_ids: HashSet<&str> = components
        .iter()
        .map(|component| component.id.as_str())
        .chain(kits.iter().map(|kit| kit.id.as_str()))
        .collect();
    let prices: Vec<PriceRecord> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            parse_price(
                item,
                &known_ids,
                format_version,
                &format!("{context}[{index}]"),
            )
        })
        .collect::<Result<_, _>>()?;
    if format_version != LEGACY_FORMAT_VERSION {
        let mut seen = HashSet::new();
        for (index, price) in prices.iter().enumerate() {
            if !seen.insert(price.id.as_str()) {
                return fail(format!(
                    "{context}[{index}].id duplicates price id {}",
                    str_repr(&price.id)
                ));
            }
        }
    }
    Ok(prices)
}

fn parse_catalog(text: &str, path: &str) -> Result<Catalog, CatalogLoadError> {
    let payload = match loads_str(text) {
        Ok(payload) => payload,
        Err(JsonError::Decode { message, pos }) => {
            let before: Vec<char> = text.chars().take(pos).collect();
            let line = before.iter().filter(|&&c| c == '\n').count() + 1;
            let column = pos - before.iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1) + 1;
            return fail(format!(
                "invalid JSON in {path} at line {line}, column {column}: {message}"
            ));
        }
        Err(JsonError::Other) => {
            return fail(format!(
                "invalid JSON in {path}: unsupported nesting or integer size"
            ));
        }
    };

    let data = require_mapping(&payload, path)?;
    reject_unknown_keys(data, ROOT_KEYS, path)?;

    let format_version = match lookup(data, "format_version") {
        None => return fail(format!("{path}: format_version is required")),
        Some(PyValue::Int(digits)) => digits,
        Some(_) => return fail(format!("{path}: format_version must be an integer")),
    };
    let format_version = match format_version.parse::<u32>() {
        Ok(version @ (LEGACY_FORMAT_VERSION | CURRENT_FORMAT_VERSION)) => version,
        _ => {
            return fail(format!(
                "{path}: unsupported catalog format_version {format_version}; \
                 supported versions are {LEGACY_FORMAT_VERSION} and {CURRENT_FORMAT_VERSION}"
            ));
        }
    };

    let updated_at = require_string(data, "updated_at", path)?;
    validate_datetime(&updated_at, &format!("{path}: updated_at"))?;
    let Some(raw_components) = lookup(data, "components") else {
        return fail(format!("{path}: components is required"));
    };
    let Some(raw_prices) = lookup(data, "prices") else {
        return fail(format!("{path}: prices is required"));
    };

    let components = parse_components(raw_components, path)?;
    let kits = match lookup(data, "kits") {
        None => Vec::new(),
        Some(raw) => parse_kits(raw, &components, path)?,
    };
    let mut prices = parse_prices(raw_prices, &components, &kits, format_version, path)?;
    let pairs = pair_prices(&components, &prices);
    prices.extend(pairs);
    if components.is_empty() && !prices.is_empty() {
        return fail(format!("{path}: prices cannot exist without components"));
    }

    let (state, explanation) = if components.is_empty() {
        (
            CatalogState::Empty,
            Some("O catálogo foi carregado, mas não contém componentes nem preços.".to_owned()),
        )
    } else {
        (CatalogState::Loaded, None)
    };
    Catalog::new(CatalogParts {
        components,
        kits,
        prices,
        format_version: Some(format_version),
        updated_at: Some(updated_at),
        state,
        explanation,
        ..CatalogParts::default()
    })
    .map_err(|error| CatalogLoadError(format!("{path} is invalid: {error}")))
}

/// Carrega e valida um arquivo de catálogo. Problemas nunca são descartados em silêncio.
pub fn load_catalog(path: &Path) -> Result<Catalog, LoadOutcome> {
    let display = path.display().to_string();
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(LoadOutcome::NotFound),
        Err(error) => {
            return Err(LoadOutcome::Invalid(CatalogLoadError(format!(
                "cannot read catalog {display}: {error}"
            ))));
        }
    };
    let text = String::from_utf8(bytes).map_err(|_| {
        LoadOutcome::Invalid(CatalogLoadError(format!(
            "catalog {display} is not valid UTF-8"
        )))
    })?;
    parse_catalog(&text, &display).map_err(LoadOutcome::Invalid)
}

/// Converte só o arquivo ausente em um estado explícito. Um arquivo inválido continua sendo erro:
/// dados vazios nunca substituem dados corrompidos.
pub fn load_catalog_or_unavailable(path: &Path) -> Result<Catalog, CatalogLoadError> {
    let normalized: PathBuf = path.components().collect();
    match load_catalog(&normalized) {
        Ok(catalog) => Ok(catalog),
        Err(LoadOutcome::NotFound) => Ok(Catalog::unavailable(format!(
            "Arquivo de catálogo não encontrado em {}.",
            normalized.display()
        ))),
        Err(LoadOutcome::Invalid(error)) => Err(error),
    }
}
