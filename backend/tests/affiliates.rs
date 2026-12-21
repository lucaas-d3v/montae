//! Saída para a loja (`GET /r/{price_id}`), registro de clique e formatação de instante UTC.

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use common::{get, make_catalog, make_component, make_price, send};
use montador_backend::api::build_app;
use montador_backend::api::offer::{Destination, click_log_line, destination};
use montador_backend::domain::enums::ComponentType;
use montador_backend::domain::price::PriceRecord;
use montador_backend::py::datetime::format_utc_iso;

fn listing() -> PriceRecord {
    let mut price = make_price("cpu1", 100_000);
    price.url = Some("https://www.loja.test/produto/cpu1".to_owned());
    price
}

fn app_with(prices: Vec<PriceRecord>) -> Router {
    build_app(make_catalog(
        vec![make_component("cpu1", ComponentType::Cpu)],
        prices,
    ))
}

#[tokio::test]
async fn redirect_goes_to_the_listing_without_cache() {
    let reply = get(&app_with(vec![listing()]), "/r/cpu1-loja-teste").await;
    assert_eq!(reply.status, StatusCode::FOUND);
    assert_eq!(
        reply.headers[header::LOCATION],
        "https://www.loja.test/produto/cpu1"
    );
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(reply.headers["x-robots-tag"], "noindex, nofollow");
    assert!(reply.body.is_empty());
}

#[tokio::test]
async fn redirect_prefers_the_affiliate_url() {
    let mut price = listing();
    price.affiliate_url = Some("https://www.loja.test/produto/cpu1?tag=montae".to_owned());
    let reply = get(&app_with(vec![price]), "/r/cpu1-loja-teste").await;
    assert_eq!(reply.status, StatusCode::FOUND);
    assert_eq!(
        reply.headers[header::LOCATION],
        "https://www.loja.test/produto/cpu1?tag=montae"
    );
}

#[tokio::test]
async fn redirect_accepts_kabum_awin_affiliate_url() {
    let mut price = PriceRecord::new(
        "cpu1",
        "KaBuM!",
        100_000,
        montador_backend::domain::enums::Currency::Brl,
        "2026-12-20T15:00:00Z",
        "teste",
    );
    price.in_stock = Some(true);
    let url = "https://www.kabum.com.br/produto/123/cpu";
    let affiliate = "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued=https%3A%2F%2Fwww.kabum.com.br%2Fproduto%2F123%2Fcpu";
    price.url = Some(url.to_owned());
    price.affiliate_url = Some(affiliate.to_owned());
    let reply = get(&app_with(vec![price]), "/r/cpu1-kabum").await;
    assert_eq!(reply.status, StatusCode::FOUND);
    assert_eq!(reply.headers[header::LOCATION], affiliate);
}

#[tokio::test]
async fn unknown_or_linkless_offers_are_not_found() {
    let without_url = make_price("cpu1", 100_000);
    let app = app_with(vec![without_url]);
    let unknown = get(&app, "/r/nao-existe").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.json()["error_code"], "NOT_FOUND");
    assert_eq!(unknown.json()["message"], "Oferta não encontrada.");

    let linkless = get(&app, "/r/cpu1-loja-teste").await;
    assert_eq!(linkless.status, StatusCode::NOT_FOUND);
    assert_eq!(linkless.json()["message"], "Oferta sem link registrado.");

    for path in ["/r/", "/r/cpu1-loja-teste/extra"] {
        assert_eq!(
            get(&app, path).await.status,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
}

#[tokio::test]
async fn redirect_only_answers_get() {
    let app = app_with(vec![listing()]);
    let reply = send(
        &app,
        Request::post("/r/cpu1-loja-teste")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(reply.headers[header::ALLOW], "GET");
}

#[tokio::test]
async fn catalog_exposes_the_price_id() {
    let body = get(&app_with(vec![listing()]), "/api/v1/catalog/components")
        .await
        .json();
    assert_eq!(body["components"][0]["prices"][0]["id"], "cpu1-loja-teste");
}

#[test]
fn click_log_has_only_offer_data_and_time() {
    let mut price = listing();
    let line = click_log_line(&price, Destination::Listing, 1_792_972_800_000_000);
    let value: serde_json::Value = serde_json::from_str(&line).unwrap();
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "at",
            "component_id",
            "destination",
            "event",
            "price_id",
            "store"
        ]
    );
    assert_eq!(value["event"], "offer_click");
    assert_eq!(value["price_id"], "cpu1-loja-teste");
    assert_eq!(value["store"], "loja-teste");
    assert_eq!(value["destination"], "listing");
    assert_eq!(value["at"], "2026-10-26T00:00:00Z");

    assert_eq!(
        destination(&price).map(|(_, kind)| kind),
        Some(Destination::Listing)
    );
    price.affiliate_url = Some("https://www.loja.test/a?tag=montae".to_owned());
    assert_eq!(
        destination(&price),
        Some(("https://www.loja.test/a?tag=montae", Destination::Affiliate))
    );
}

#[test]
fn utc_iso_format_has_second_precision() {
    assert_eq!(format_utc_iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(
        format_utc_iso(1_792_972_800_999_999),
        "2026-10-26T00:00:00Z"
    );
    assert_eq!(format_utc_iso(-1), "1969-12-31T23:59:59Z");
}
