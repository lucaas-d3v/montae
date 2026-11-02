//! Escrita do catálogo no formato de `data/catalog.json`.
//!
//! A saída é a mesma do arquivo versionado: indentação de 2 espaços, UTF-8 sem escape de acentos, sem
//! quebra de linha final e as chaves na ordem em que o carregador as documenta. Com isso, exportar do
//! banco um catálogo importado do arquivo devolve o arquivo byte a byte, e a revisão no Git mostra só o
//! que mudou de verdade.
//!
//! Campos opcionais do componente saem como `null` quando desconhecidos. No preço, `url`, `in_stock` e
//! `note` também; `affiliate_url`, `shipping_available`, `shipping_note` e `origin` só aparecem quando
//! têm valor. `spec_conflicts` só aparece quando há conflito. Nas duas formas, ausência e `null` são
//! carregados da mesma maneira.

use serde::Serialize;

use super::Catalog;
use crate::domain::component::{Component, Specs};
use crate::domain::enums::{ComponentType, Currency, OfferOrigin, Platform};
use crate::domain::price::PriceRecord;

#[derive(Serialize)]
struct CatalogFile<'a> {
    format_version: u32,
    updated_at: Option<&'a str>,
    components: Vec<ComponentFile<'a>>,
    prices: Vec<PriceFile<'a>>,
}

#[derive(Serialize)]
struct ComponentFile<'a> {
    id: &'a str,
    component_type: ComponentType,
    name: &'a str,
    brand: Option<&'a str>,
    platform: Platform,
    socket: Option<&'a str>,
    specs: &'a Specs,
    notes: Option<&'a str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    spec_conflicts: &'a [String],
    image_url: Option<&'a str>,
    image_source_url: Option<&'a str>,
    image_verified_at: Option<&'a str>,
}

#[derive(Serialize)]
struct PriceFile<'a> {
    component_id: &'a str,
    store: &'a str,
    price_cents: u64,
    currency: Currency,
    url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    affiliate_url: Option<&'a str>,
    in_stock: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shipping_available: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shipping_note: Option<&'a str>,
    observed_at: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<OfferOrigin>,
    source: &'a str,
    note: Option<&'a str>,
}

impl<'a> From<&'a Component> for ComponentFile<'a> {
    fn from(component: &'a Component) -> Self {
        Self {
            id: &component.id,
            component_type: component.component_type,
            name: &component.name,
            brand: component.brand.as_deref(),
            platform: component.platform,
            socket: component.socket.as_deref(),
            specs: &component.specs,
            notes: component.notes.as_deref(),
            spec_conflicts: &component.spec_conflicts,
            image_url: component.image_url.as_deref(),
            image_source_url: component.image_source_url.as_deref(),
            image_verified_at: component.image_verified_at.as_deref(),
        }
    }
}

impl<'a> From<&'a PriceRecord> for PriceFile<'a> {
    fn from(price: &'a PriceRecord) -> Self {
        Self {
            component_id: &price.component_id,
            store: &price.store,
            price_cents: price.price_cents,
            currency: price.currency,
            url: price.url.as_deref(),
            affiliate_url: price.affiliate_url.as_deref(),
            in_stock: price.in_stock,
            shipping_available: price.shipping_available,
            shipping_note: price.shipping_note.as_deref(),
            observed_at: &price.last_updated_iso8601,
            origin: price.origin,
            source: &price.source,
            note: price.note.as_deref(),
        }
    }
}

/// O catálogo no formato de `data/catalog.json`. Um catálogo carregado do arquivo sempre tem
/// `format_version`; sem ele, vale a única versão suportada.
pub fn to_canonical_json(catalog: &Catalog) -> String {
    let file = CatalogFile {
        format_version: catalog.format_version.unwrap_or(1),
        updated_at: catalog.updated_at.as_deref(),
        components: catalog.components.iter().map(ComponentFile::from).collect(),
        prices: catalog.prices.iter().map(PriceFile::from).collect(),
    };
    serde_json::to_string_pretty(&file).expect("o catálogo é sempre serializável")
}
