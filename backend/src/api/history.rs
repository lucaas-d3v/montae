//! `GET /api/v1/catalog/components/{id}/price-history`: histórico público de preços (RF-20, RF-23 a
//! RF-30; P-03).
//!
//! A camada HTTP só valida a consulta, escolhe a moeda e serializa: as séries saem de
//! `montae_core::lifecycle::history::build`. O histórico vem do banco e fica em memória enquanto a
//! revisão do catálogo não muda; sem banco (modo arquivo), não há histórico a mostrar.

use axum::http::StatusCode;
use axum::response::Response;
use serde::Serialize;

use super::errors::{ApiError, json_response};
use crate::catalog::MICROS_PER_DAY;
use crate::domain::enums::Currency;
use crate::domain::price::format_utc_micros;
use crate::lifecycle::history::{OfferHistory, Period, SeriesPoint, build};
use crate::lifecycle::offer::{OfferStatus, StatusReason};
use crate::py::text::parse_query;
use crate::source::CatalogSource;

/// Prefixo e sufixo do caminho; o meio é o id do componente.
const PREFIX: &str = "/api/v1/catalog/components/";
const SUFFIX: &str = "/price-history";
/// Ids do catálogo são curtos; um id maior que isto nem chega a ser procurado.
const MAX_ID_LENGTH: usize = 200;

/// Id do componente num caminho de histórico, já decodificado.
pub fn component_in_path(path: &str) -> Option<&str> {
    let id = path.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    (!id.is_empty() && id.len() <= MAX_ID_LENGTH && !id.contains('/')).then_some(id)
}

#[derive(Serialize)]
struct PointOut {
    at: String,
    price_cents: Option<u64>,
}

fn points(series: &[SeriesPoint]) -> Vec<PointOut> {
    series
        .iter()
        .map(|point| PointOut {
            at: format_utc_micros(point.at),
            price_cents: point.price_cents,
        })
        .collect()
}

#[derive(Serialize)]
struct OfferSeriesOut<'a> {
    store: &'a str,
    url: Option<&'a str>,
    status: OfferStatus,
    status_reason: Option<StatusReason>,
    last_verified_at: String,
    points: Vec<PointOut>,
}

#[derive(Serialize)]
struct PriceHistoryResponse<'a> {
    component_id: &'a str,
    component_status: &'static str,
    currency: Currency,
    period: &'static str,
    from: Option<String>,
    to: String,
    lowest_price_cents: Option<u64>,
    lowest_price_at: Option<String>,
    highest_price_cents: Option<u64>,
    highest_price_at: Option<String>,
    lowest_series: Vec<PointOut>,
    offers: Vec<OfferSeriesOut<'a>>,
    catalog_version: i64,
}

fn unavailable(details: &str) -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "HISTORY_UNAVAILABLE",
        "O histórico de preços está indisponível agora.",
        Some(details.to_owned()),
    )
}

fn invalid(details: &str) -> ApiError {
    ApiError::validation(details.to_owned())
}

/// `period` (`7d`, `30d`, `90d` ou `all`; padrão `30d`) e `currency` (`BRL`, `USD` ou `EUR`; padrão
/// `BRL`). Outros parâmetros são ignorados, como no restante da API.
fn parse(query: &str) -> Result<(Period, Currency), ApiError> {
    let mut period = Period::DEFAULT;
    let mut currency = Currency::Brl;
    for (name, value) in parse_query(query) {
        match name.as_str() {
            "period" => {
                period = Period::parse(&value)
                    .ok_or_else(|| invalid("period deve ser 7d, 30d, 90d ou all"))?;
            }
            "currency" => {
                currency = Currency::parse(&value)
                    .ok_or_else(|| invalid("currency deve ser BRL, USD ou EUR"))?;
            }
            _ => {}
        }
    }
    Ok((period, currency))
}

/// Responde o histórico de `component_id` no instante `now`.
pub async fn price_history(
    source: &CatalogSource,
    component_id: &str,
    query: &str,
    now: i64,
) -> Result<Response, ApiError> {
    let Some(database) = source.database() else {
        return Err(unavailable(
            "Esta instância lê o catálogo de arquivo; o histórico de preços só existe com o banco de dados.",
        ));
    };
    let (period, currency) = parse(query)?;
    database.mark_traffic();
    let snapshot = database.snapshot();
    let Some(version) = snapshot.version else {
        return Err(unavailable(
            "O banco de dados ainda não respondeu; tente de novo em alguns segundos.",
        ));
    };
    // Só componentes que o catálogo conhece, ativos ou descontinuados (RF-22): id desconhecido não chega
    // ao banco.
    if !snapshot.components.contains_key(component_id) {
        return Err(ApiError::component_not_found());
    }
    let data = database
        .history(component_id, version)
        .await
        .map_err(|error| {
            tracing::warn!("histórico de preços indisponível: {error}");
            unavailable("Não foi possível ler o histórico agora; tente de novo em alguns segundos.")
        })?
        .ok_or_else(ApiError::component_not_found)?;

    // Moedas nunca se misturam: só as ofertas na moeda pedida entram no gráfico.
    let offers: Vec<_> = data
        .offers
        .iter()
        .filter(|offer| offer.currency == currency)
        .collect();
    let histories: Vec<OfferHistory> = offers.iter().map(|offer| offer.history.clone()).collect();
    let max_age = i64::from(snapshot.catalog.max_price_age_days) * MICROS_PER_DAY;
    let chart = build(&histories, period, now, max_age);
    let body = PriceHistoryResponse {
        component_id,
        component_status: data.status.as_str(),
        currency,
        period: period.as_str(),
        from: chart.from.map(format_utc_micros),
        to: format_utc_micros(chart.to),
        lowest_price_cents: chart.lowest_price.map(|extreme| extreme.price_cents),
        lowest_price_at: chart
            .lowest_price
            .map(|extreme| format_utc_micros(extreme.at)),
        highest_price_cents: chart.highest_price.map(|extreme| extreme.price_cents),
        highest_price_at: chart
            .highest_price
            .map(|extreme| format_utc_micros(extreme.at)),
        lowest_series: points(&chart.lowest),
        offers: offers
            .iter()
            .zip(&chart.offers)
            .map(|(offer, series)| OfferSeriesOut {
                store: &offer.store,
                url: offer.url.as_deref(),
                status: offer.status.status,
                status_reason: offer.status.reason,
                last_verified_at: format_utc_micros(offer.history.verified_at),
                points: points(series),
            })
            .collect(),
        catalog_version: data.revision,
    };
    Ok(json_response(
        StatusCode::OK,
        serde_json::to_vec(&body).expect("as respostas são sempre serializáveis"),
    ))
}
