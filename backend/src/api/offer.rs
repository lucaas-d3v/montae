//! Saída para a loja: `GET /r/{price_id}` registra o clique e redireciona para o anúncio.
//!
//! O destino vem só do catálogo: `affiliate_url` quando existe, senão `url`. O registro do clique é
//! uma linha JSON sem IP, user agent, referrer nem qualquer dado da pessoa.

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::app::quote_url;
use super::errors::ApiError;
use crate::catalog::Catalog;
use crate::domain::price::PriceRecord;
use crate::py::datetime::format_utc_iso;

/// Alvo de log dos cliques, para filtrar com `RUST_LOG` ou `grep`.
pub const CLICK_LOG_TARGET: &str = "montae::offer_click";

/// Prefixo das rotas de saída para a loja.
pub const OFFER_PREFIX: &str = "/r/";

/// Para onde o clique foi enviado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Affiliate,
    Listing,
}

impl Destination {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Affiliate => "affiliate",
            Self::Listing => "listing",
        }
    }
}

/// Destino do redirecionamento de um preço, se ele tiver algum link.
pub fn destination(price: &PriceRecord) -> Option<(&str, Destination)> {
    price
        .affiliate_url
        .as_deref()
        .map(|url| (url, Destination::Affiliate))
        .or_else(|| price.url.as_deref().map(|url| (url, Destination::Listing)))
}

/// Linha JSON de um clique: só id, componente, loja, tipo de destino e instante.
pub fn click_log_line(price: &PriceRecord, destination: Destination, utc_micros: i64) -> String {
    json!({
        "event": "offer_click",
        "price_id": price.id,
        "component_id": price.component_id,
        "store": price.store,
        "destination": destination.as_str(),
        "at": format_utc_iso(utc_micros),
    })
    .to_string()
}

fn not_found(message: &'static str) -> Response {
    ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", message, None).into_response()
}

/// `302` para a loja, sem cache, ou `404` quando o preço não existe ou não tem link.
pub fn offer_redirect(catalog: &Catalog, price_id: &str, now_utc_micros: i64) -> Response {
    let Some(price) = catalog.price_by_id(price_id) else {
        return not_found("Oferta não encontrada.");
    };
    let Some((target, kind)) = destination(price) else {
        return not_found("Oferta sem link registrado.");
    };
    let Ok(location) = HeaderValue::from_str(&quote_url(target)) else {
        return not_found("Oferta sem link registrado.");
    };
    tracing::info!(target: CLICK_LOG_TARGET, "{}", click_log_line(price, kind, now_utc_micros));
    let mut response = StatusCode::FOUND.into_response();
    let headers = response.headers_mut();
    headers.insert(header::LOCATION, location);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        "x-robots-tag",
        HeaderValue::from_static("noindex, nofollow"),
    );
    response
}
