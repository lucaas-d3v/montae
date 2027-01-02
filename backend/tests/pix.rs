//! Pagamento no PIX: escolha da oferta e soma do total.

mod common;

use common::{DEFAULT_PRICES, Standard, make_catalog, make_price};
use montador_backend::catalog::Catalog;
use montador_backend::domain::enums::Currency;
use montador_backend::domain::mount::{Buying, MountRequest};
use montador_backend::domain::price::{PriceRecord, parse_utc_micros};
use montador_backend::mounting::generator::{materialize, search_at};

fn offer(store: &str, cents: u64, pix: Option<u64>) -> PriceRecord {
    let mut price = make_price("cpu1", cents);
    price.id = format!("cpu1-{store}");
    store.clone_into(&mut price.store);
    price.pix_price_cents = pix;
    price
}

/// A loja A é a mais barata no cartão; a B, no PIX.
fn catalog() -> Catalog {
    let (components, mut prices) = Standard {
        prices: Some(
            DEFAULT_PRICES
                .into_iter()
                .filter(|(id, _)| *id != "cpu1")
                .collect(),
        ),
        ..Standard::default()
    }
    .parts();
    prices.push(offer("a", 100_000, None));
    prices.push(offer("b", 110_000, Some(90_000)));
    make_catalog(components, prices)
}

fn now(catalog: &Catalog) -> i64 {
    parse_utc_micros(&catalog.prices[0].last_updated_iso8601).unwrap()
}

#[test]
fn paying_with_pix_can_change_the_store() {
    let catalog = catalog();
    let now = now(&catalog);
    let store = |pix| {
        catalog
            .offer_for(
                "cpu1",
                Currency::Brl,
                Buying {
                    pay_with_pix: pix,
                    ..Buying::default()
                },
                now,
            )
            .unwrap()
            .store
            .clone()
    };
    assert_eq!(store(false), "a");
    assert_eq!(store(true), "b");
}

#[test]
fn the_total_and_the_budget_follow_the_payment() {
    let catalog = catalog();
    let now = now(&catalog);
    // Cartão: 280 mil. PIX: 270 mil, com o resto das lojas sem informar desconto.
    let total = |budget, pay_with_pix| {
        let request = MountRequest {
            pay_with_pix,
            ..MountRequest::new(budget)
        };
        let found = search_at(&catalog, &request, 0, now).unwrap();
        let config = materialize(&catalog, &found.candidates[0], &request, now);
        // A busca e a montagem completa precisam somar a mesma coisa.
        assert_eq!(
            found.candidates[0].total_cents,
            config.total.map(|total| total.amount_cents)
        );
        (
            config.total.unwrap().amount_cents,
            config.recommendation_status.as_str(),
        )
    };
    assert_eq!(total(275_000, false), (280_000, "review"));
    assert_eq!(total(275_000, true), (270_000, "recommended"));
}

/// Mesma peça pelo mesmo preço: fica a oferta com link de afiliado, venha ela antes ou depois. Um centavo a mais já perde.
#[test]
fn a_tie_goes_to_the_offer_that_pays_and_a_higher_price_never_does() {
    for (cents, expected) in [(100_000, "pays"), (100_001, "a")] {
        let (components, mut prices) = Standard {
            prices: Some(
                DEFAULT_PRICES
                    .into_iter()
                    .filter(|(id, _)| *id != "cpu1")
                    .collect(),
            ),
            ..Standard::default()
        }
        .parts();
        let mut pays = offer("pays", cents, None);
        pays.url = Some("https://shopee.com.br/product/1/2".to_owned());
        pays.affiliate_url = Some("https://s.shopee.com.br/abc".to_owned());
        prices.push(offer("a", 100_000, None));
        prices.push(pays);
        let catalog = make_catalog(components, prices);
        let chosen = catalog
            .offer_for("cpu1", Currency::Brl, Buying::default(), now(&catalog))
            .unwrap();
        assert_eq!(chosen.store, expected);
    }
}
