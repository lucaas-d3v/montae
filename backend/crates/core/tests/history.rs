//! Séries do gráfico público de preços (RF-20, RF-24 a RF-30; P-03).

use montae_core::catalog::MICROS_PER_DAY;
use montae_core::domain::price::parse_utc_micros;
use montae_core::lifecycle::MICROS_PER_HOUR;
use montae_core::lifecycle::history::{
    DayPoint, Extreme, HistoryEvent, OfferHistory, Period, SeriesPoint, build,
};
use montae_core::lifecycle::offer::{OfferEventKind, OfferStatus};

const MAX_AGE: i64 = 7 * MICROS_PER_DAY;

fn now() -> i64 {
    parse_utc_micros("2026-11-02T12:00:00Z").unwrap()
}

fn days_ago(days: i64) -> i64 {
    now() - days * MICROS_PER_DAY
}

fn day(price: u64, at: i64) -> DayPoint {
    DayPoint {
        first_price_cents: price,
        first_at: at,
        last_price_cents: price,
        last_at: at,
    }
}

fn offer(points: Vec<DayPoint>, events: Vec<HistoryEvent>) -> OfferHistory {
    let last = points.iter().map(|p| (p.last_at, p.last_price_cents)).max();
    OfferHistory {
        verified_at: now() - MICROS_PER_HOUR,
        price_cents: last.map_or(1, |(_, price)| price),
        in_stock: Some(true),
        status: OfferStatus::Active,
        origin: None,
        points,
        events,
    }
}

fn line(points: &[(i64, Option<u64>)]) -> Vec<SeriesPoint> {
    points
        .iter()
        .map(|&(at, price_cents)| SeriesPoint { at, price_cents })
        .collect()
}

fn event(kind: OfferEventKind, price_cents: Option<u64>, at: i64) -> HistoryEvent {
    HistoryEvent {
        kind,
        price_cents,
        at,
    }
}

#[test]
fn periods_follow_the_specification() {
    assert_eq!(Period::DEFAULT, Period::Last30Days);
    for (text, days) in [
        ("7d", Some(7)),
        ("30d", Some(30)),
        ("90d", Some(90)),
        ("all", None),
    ] {
        let period = Period::parse(text).unwrap();
        assert_eq!(period.as_str(), text);
        assert_eq!(period.days(), days);
    }
    for invalid in ["", "1d", "30", "ALL", "365d"] {
        assert_eq!(Period::parse(invalid), None);
    }
}

#[test]
fn a_steady_price_draws_from_the_window_start_to_now() {
    let history = build(
        &[offer(vec![day(100_000, days_ago(40))], vec![])],
        Period::Last30Days,
        now(),
        MAX_AGE,
    );
    assert_eq!(history.from, Some(days_ago(30)));
    assert_eq!(history.to, now());
    let expected = line(&[(days_ago(30), Some(100_000)), (now(), Some(100_000))]);
    assert_eq!(history.offers, std::slice::from_ref(&expected));
    assert_eq!(history.lowest, expected);
    assert_eq!(
        history.lowest_price,
        Some(Extreme {
            price_cents: 100_000,
            at: days_ago(30)
        })
    );
    assert_eq!(history.highest_price, history.lowest_price);
}

#[test]
fn first_and_last_of_a_day_become_two_points() {
    let busy_day = DayPoint {
        first_price_cents: 90_000,
        first_at: days_ago(3),
        last_price_cents: 85_000,
        last_at: days_ago(3) + 8 * MICROS_PER_HOUR,
    };
    let history = build(
        &[offer(vec![day(100_000, days_ago(10)), busy_day], vec![])],
        Period::Last7Days,
        now(),
        MAX_AGE,
    );
    assert_eq!(
        history.offers[0],
        line(&[
            (days_ago(7), Some(100_000)),
            (days_ago(3), Some(90_000)),
            (days_ago(3) + 8 * MICROS_PER_HOUR, Some(85_000)),
            (now(), Some(85_000)),
        ])
    );
    assert_eq!(history.lowest_price.unwrap().price_cents, 85_000);
    assert_eq!(history.highest_price.unwrap().price_cents, 100_000);
}

#[test]
fn being_sold_out_breaks_the_line_and_coming_back_resumes_it() {
    let history = build(
        &[offer(
            vec![day(100_000, days_ago(20)), day(95_000, days_ago(5))],
            vec![
                event(OfferEventKind::BecameUnavailable, None, days_ago(10)),
                event(OfferEventKind::BecameAvailable, Some(95_000), days_ago(5)),
            ],
        )],
        Period::Last30Days,
        now(),
        MAX_AGE,
    );
    assert_eq!(
        history.offers[0],
        line(&[
            (days_ago(20), Some(100_000)),
            (days_ago(10), None),
            (days_ago(5), Some(95_000)),
            (now(), Some(95_000)),
        ])
    );
    // Sem oferta com linha, o menor preço também é interrompido.
    assert_eq!(history.lowest, history.offers[0]);
}

#[test]
fn a_sold_out_offer_at_the_end_has_no_line_to_now() {
    let mut sold_out = offer(
        vec![day(100_000, days_ago(20))],
        vec![event(OfferEventKind::BecameUnavailable, None, days_ago(2))],
    );
    sold_out.in_stock = Some(false);
    let history = build(&[sold_out], Period::Last30Days, now(), MAX_AGE);
    assert_eq!(
        history.offers[0],
        line(&[(days_ago(20), Some(100_000)), (days_ago(2), None)])
    );
}

#[test]
fn a_stale_offer_stops_at_its_last_verification() {
    let mut stale = offer(vec![day(100_000, days_ago(20))], vec![]);
    stale.verified_at = days_ago(10);
    let history = build(&[stale], Period::Last30Days, now(), MAX_AGE);
    assert_eq!(
        history.offers[0],
        line(&[(days_ago(20), Some(100_000)), (days_ago(10), Some(100_000))])
    );
    // Depois do último dado verificado, o gráfico não mostra preço nenhum.
    assert_eq!(
        history.lowest,
        line(&[(days_ago(20), Some(100_000)), (days_ago(10), None)])
    );

    // Verificado antes da janela inteira: nada a desenhar no período.
    let mut older = offer(vec![day(100_000, days_ago(40))], vec![]);
    older.verified_at = days_ago(35);
    let empty = build(&[older], Period::Last30Days, now(), MAX_AGE);
    assert!(empty.offers[0].is_empty() && empty.lowest.is_empty());
    assert_eq!((empty.lowest_price, empty.highest_price), (None, None));
}

#[test]
fn a_suspended_offer_stops_at_the_last_accepted_price() {
    let mut suspended = offer(
        vec![day(100_000, days_ago(20))],
        vec![
            // A suspeita nunca vira ponto (P-03).
            event(OfferEventKind::Suspected, Some(40_000), days_ago(1)),
        ],
    );
    suspended.status = OfferStatus::Suspended;
    suspended.verified_at = days_ago(2);
    let history = build(&[suspended], Period::Last30Days, now(), MAX_AGE);
    assert_eq!(
        history.offers[0],
        line(&[(days_ago(20), Some(100_000)), (days_ago(2), Some(100_000))])
    );
}

#[test]
fn a_removed_offer_keeps_its_past_and_ends_at_the_removal() {
    let mut removed = offer(
        vec![day(100_000, days_ago(20))],
        vec![event(OfferEventKind::Removed, None, days_ago(4))],
    );
    removed.status = OfferStatus::Removed;
    removed.verified_at = days_ago(5);
    let history = build(&[removed], Period::All, now(), MAX_AGE);
    assert_eq!(history.from, None);
    assert_eq!(
        history.offers[0],
        line(&[(days_ago(20), Some(100_000)), (days_ago(4), None)])
    );
}

#[test]
fn the_lowest_line_switches_stores_when_the_cheapest_sells_out() {
    let cheap = offer(
        vec![day(90_000, days_ago(20))],
        vec![event(OfferEventKind::BecameUnavailable, None, days_ago(6))],
    );
    let mut cheap = cheap;
    cheap.in_stock = Some(false);
    let dear = offer(vec![day(100_000, days_ago(25))], vec![]);
    let history = build(&[cheap, dear], Period::Last30Days, now(), MAX_AGE);
    assert_eq!(
        history.lowest,
        line(&[
            (days_ago(25), Some(100_000)),
            (days_ago(20), Some(90_000)),
            (days_ago(6), Some(100_000)),
            (now(), Some(100_000)),
        ])
    );
    assert_eq!(
        history.lowest_price,
        Some(Extreme {
            price_cents: 90_000,
            at: days_ago(20)
        })
    );
    assert_eq!(history.highest_price.unwrap().price_cents, 100_000);
}

#[test]
fn every_period_filters_the_same_history() {
    let offers = [offer(
        vec![
            day(120_000, days_ago(200)),
            day(110_000, days_ago(60)),
            day(100_000, days_ago(20)),
            day(90_000, days_ago(3)),
        ],
        vec![],
    )];
    let highest: Vec<u64> = Period::ALL
        .iter()
        .map(|&period| {
            build(&offers, period, now(), MAX_AGE)
                .highest_price
                .unwrap()
                .price_cents
        })
        .collect();
    // Cada janela começa no preço em vigor no seu início: 100.000 há 7 dias, 110.000 há 30 e 120.000 há
    // 90 dias.
    assert_eq!(highest, [100_000, 110_000, 120_000, 120_000]);
    let all = build(&offers, Period::All, now(), MAX_AGE);
    assert_eq!(all.offers[0].first().unwrap().at, days_ago(200));
    assert_eq!(all.lowest_price.unwrap().price_cents, 90_000);
}

#[test]
fn repeated_points_are_drawn_once() {
    // O retorno grava o evento e, quando o preço muda, também o ponto do dia: a série não repete.
    let history = build(
        &[offer(
            vec![day(100_000, days_ago(20)), day(95_000, days_ago(5))],
            vec![
                event(OfferEventKind::BecameUnavailable, None, days_ago(10)),
                event(OfferEventKind::BecameAvailable, Some(95_000), days_ago(5)),
                event(
                    OfferEventKind::AvailabilityUnknown,
                    Some(95_000),
                    days_ago(4),
                ),
            ],
        )],
        Period::All,
        now(),
        MAX_AGE,
    );
    let at_return = history.offers[0]
        .iter()
        .filter(|point| point.at == days_ago(5))
        .count();
    assert_eq!(at_return, 1);
    // Só o último ponto repete o preço: ele marca até onde o dado vale.
    let points = &history.offers[0];
    assert!(
        points[..points.len() - 1]
            .windows(2)
            .all(|pair| pair[0].price_cents != pair[1].price_cents)
    );
    assert_eq!(points.last().unwrap().at, now());
}

#[test]
fn no_history_means_no_line_and_no_extremes() {
    let history = build(&[offer(vec![], vec![])], Period::Last30Days, now(), MAX_AGE);
    assert_eq!(history.offers, [Vec::<SeriesPoint>::new()]);
    assert!(history.lowest.is_empty());
    assert_eq!(history.lowest_price, None);
    let none = build(&[], Period::Last30Days, now(), MAX_AGE);
    assert!(none.offers.is_empty() && none.lowest.is_empty());
}
