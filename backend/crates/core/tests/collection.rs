//! Regras da coleta automática (M4): agenda da fila, validação do que a fonte devolve, limiar de preço
//! suspeito configurável e validade de 6 horas para fonte oficial.

use montae_core::catalog::{Catalog, CatalogParts, MICROS_PER_DAY, OFFICIAL_MAX_AGE_MICROS};
use montae_core::domain::component::Component;
use montae_core::domain::enums::{ComponentType, Currency, OfferOrigin};
use montae_core::domain::price::{PriceRecord, format_utc_micros, parse_utc_micros};
use montae_core::lifecycle::MICROS_PER_HOUR;
use montae_core::lifecycle::collect::{RawPrice, Rejection, validate};
use montae_core::lifecycle::offer::{
    Observation, ObservationError, ObservationKind, SuspectPolicy, observe, observe_with,
};
use montae_core::lifecycle::schedule::{
    Finished, QueueView, SchedulePolicy, attempt_limit, next_attempt,
};
use montae_core::lifecycle::store::{AttemptOutcome, StoreState, StoreStatus, after_attempt};

const MINUTE: i64 = 60_000_000;

fn at(text: &str) -> i64 {
    parse_utc_micros(text).unwrap()
}

fn t0() -> i64 {
    at("2026-11-03T10:00:00Z")
}

// ---- Agenda da fila (RF-01, RF-76 a RF-80)

fn failing(failures: u32) -> StoreState {
    StoreState {
        status: if failures >= 3 {
            StoreStatus::Suspended
        } else if failures > 0 {
            StoreStatus::Degraded
        } else {
            StoreStatus::Active
        },
        consecutive_failures: failures,
        suspended_at: (failures >= 3).then(t0),
        revalidation_cutoff: None,
        last_success_at: None,
    }
}

fn finished(outcome: AttemptOutcome) -> Finished {
    Finished {
        outcome,
        hit_long_limit: false,
        long_limit_streak: 0,
        at: t0(),
    }
}

const BUSY: QueueView = QueueView {
    other_due: 3,
    other_due_healthy: 2,
};
const ALONE: QueueView = QueueView {
    other_due: 0,
    other_due_healthy: 0,
};

#[test]
fn a_healthy_store_is_collected_every_hour() {
    let policy = SchedulePolicy::SPECIFIED;
    let next = next_attempt(
        &policy,
        &failing(0),
        finished(AttemptOutcome::Success),
        BUSY,
    );
    assert_eq!(next - t0(), MICROS_PER_HOUR);
    // Interrupção pelo worker não é culpa da loja: tenta de novo na hora.
    let next = next_attempt(
        &policy,
        &failing(1),
        finished(AttemptOutcome::Interrupted),
        BUSY,
    );
    assert_eq!(next, t0());
}

#[test]
fn a_failure_goes_to_the_end_of_the_queue_or_waits_two_hours_when_alone() {
    let policy = SchedulePolicy::SPECIFIED;
    for outcome in [AttemptOutcome::Failure, AttemptOutcome::Timeout] {
        let busy = next_attempt(&policy, &failing(1), finished(outcome), BUSY);
        assert_eq!(busy - t0(), 15 * MINUTE, "{outcome:?}");
        let alone = next_attempt(&policy, &failing(2), finished(outcome), ALONE);
        assert_eq!(alone - t0(), 2 * MICROS_PER_HOUR, "{outcome:?}");
    }
}

#[test]
fn three_failures_push_the_next_attempt_to_the_next_day() {
    let policy = SchedulePolicy::SPECIFIED;
    for failures in [3, 4, 9] {
        for queue in [BUSY, ALONE] {
            let next = next_attempt(
                &policy,
                &failing(failures),
                finished(AttemptOutcome::Failure),
                queue,
            );
            assert_eq!(next - t0(), 24 * MICROS_PER_HOUR, "{failures} falhas");
        }
    }
}

#[test]
fn hitting_the_long_limit_backs_off_up_to_a_day() {
    let policy = SchedulePolicy::SPECIFIED;
    let delays: Vec<i64> = (1..=6)
        .map(|streak| {
            next_attempt(
                &policy,
                &failing(1),
                Finished {
                    outcome: AttemptOutcome::Timeout,
                    hit_long_limit: true,
                    long_limit_streak: streak,
                    at: t0(),
                },
                ALONE,
            ) - t0()
        })
        .collect();
    assert_eq!(
        delays,
        [2, 4, 8, 16, 24, 24].map(|hours| hours * MICROS_PER_HOUR)
    );
}

#[test]
fn the_long_limit_is_only_for_one_or_two_problematic_stores() {
    let policy = SchedulePolicy::SPECIFIED;
    let hour = MICROS_PER_HOUR;
    // Loja saudável: sempre o limite normal (RF-76).
    assert_eq!(attempt_limit(&policy, &failing(0), ALONE), hour);
    // Problemática sozinha, ou com outra problemática: pode insistir até 2 horas (RF-77).
    assert_eq!(attempt_limit(&policy, &failing(1), ALONE), 2 * hour);
    let one_more = QueueView {
        other_due: 1,
        other_due_healthy: 0,
    };
    assert_eq!(attempt_limit(&policy, &failing(1), one_more), 2 * hour);
    // Três problemáticas, ou alguma saudável esperando: limite normal.
    let two_more = QueueView {
        other_due: 2,
        other_due_healthy: 0,
    };
    assert_eq!(attempt_limit(&policy, &failing(1), two_more), hour);
    assert_eq!(attempt_limit(&policy, &failing(2), BUSY), hour);
}

#[test]
fn the_store_and_the_schedule_agree_on_three_failures() {
    // Sequência real: três falhas com outras lojas na fila suspendem a loja e adiam para o dia seguinte.
    let policy = SchedulePolicy::SPECIFIED;
    let mut state = StoreState::ACTIVE;
    let mut clock = t0();
    let mut delays = Vec::new();
    for _ in 0..3 {
        state = after_attempt(&state, AttemptOutcome::Failure, clock);
        let next = next_attempt(
            &policy,
            &state,
            Finished {
                at: clock,
                ..finished(AttemptOutcome::Failure)
            },
            BUSY,
        );
        delays.push((next - clock) / MINUTE);
        clock = next;
    }
    assert_eq!(state.status, StoreStatus::Suspended);
    // As falhas contadas ficam a pelo menos 15 min uma da outra (C-14, provisório).
    assert_eq!(delays, [15, 15, 24 * 60]);
}

// ---- Validação do item da fonte (passos 1 a 3)

fn raw(price: Option<i64>, currency: Option<&str>, in_stock: Option<bool>) -> RawPrice {
    RawPrice {
        price_cents: price,
        currency: currency.map(str::to_owned),
        in_stock,
        observed_at: Some(t0()),
    }
}

#[test]
fn a_valid_item_becomes_an_observation_keeping_unknown_stock() {
    let observation = validate(
        OfferOrigin::Feed,
        &raw(Some(69_999), Some(" BRL "), None),
        Currency::Brl,
    )
    .unwrap();
    assert_eq!(
        observation,
        Observation {
            price_cents: 69_999,
            currency: Currency::Brl,
            in_stock: None,
            observed_at: t0(),
        }
    );
}

#[test]
fn invalid_items_are_rejected_with_a_reason() {
    let cases = [
        (
            OfferOrigin::Manual,
            raw(Some(1), Some("BRL"), Some(true)),
            Rejection::NotOfficial,
        ),
        (
            OfferOrigin::Api,
            raw(None, Some("BRL"), Some(true)),
            Rejection::MissingPrice,
        ),
        (
            OfferOrigin::Api,
            raw(Some(0), Some("BRL"), Some(true)),
            Rejection::InvalidPrice,
        ),
        (
            OfferOrigin::Api,
            raw(Some(-5), Some("BRL"), Some(true)),
            Rejection::InvalidPrice,
        ),
        (
            OfferOrigin::Api,
            raw(Some(100), None, Some(true)),
            Rejection::MissingCurrency,
        ),
        (
            OfferOrigin::Api,
            raw(Some(100), Some(" "), Some(true)),
            Rejection::MissingCurrency,
        ),
        (
            OfferOrigin::Api,
            raw(Some(100), Some("BTC"), Some(true)),
            Rejection::UnknownCurrency,
        ),
        (
            OfferOrigin::Api,
            raw(Some(100), Some("brl"), Some(true)),
            Rejection::UnknownCurrency,
        ),
        (
            OfferOrigin::Api,
            raw(Some(100), Some("USD"), Some(true)),
            Rejection::CurrencyMismatch,
        ),
    ];
    for (origin, item, expected) in cases {
        assert_eq!(
            validate(origin, &item, Currency::Brl),
            Err(expected),
            "{item:?}"
        );
    }
    let mut undated = raw(Some(100), Some("BRL"), None);
    undated.observed_at = None;
    assert_eq!(
        validate(OfferOrigin::Feed, &undated, Currency::Brl),
        Err(Rejection::MissingObservedAt)
    );
    assert_eq!(
        Rejection::from_observation(ObservationError::Conflict).code(),
        "conflicting_observation"
    );
}

// ---- Limiar de preço suspeito configurável (C-05, provisório)

#[test]
fn the_suspect_threshold_is_configurable_and_guarded() {
    assert!(SuspectPolicy::PROVISIONAL.validated().is_ok());
    let strict = SuspectPolicy {
        drop_percent: 20,
        rise_percent: 30,
        confirmations: 2,
        recheck_micros: 30 * MINUTE,
    }
    .validated()
    .unwrap();
    assert!(strict.is_suspect(100_000, 80_000));
    assert!(!strict.is_suspect(100_000, 80_001));
    assert!(strict.is_suspect(100_000, 130_000));
    for invalid in [
        SuspectPolicy {
            drop_percent: 0,
            ..SuspectPolicy::PROVISIONAL
        },
        SuspectPolicy {
            drop_percent: 100,
            ..SuspectPolicy::PROVISIONAL
        },
        SuspectPolicy {
            rise_percent: 0,
            ..SuspectPolicy::PROVISIONAL
        },
        SuspectPolicy {
            confirmations: 1,
            ..SuspectPolicy::PROVISIONAL
        },
    ] {
        assert!(invalid.validated().is_err(), "{invalid:?}");
    }

    // Com 2 confirmações e 30 min, o preço confirmado volta antes do que no limiar provisório.
    let first = observe(
        None,
        &Observation {
            price_cents: 100_000,
            currency: Currency::Brl,
            in_stock: Some(true),
            observed_at: t0(),
        },
        t0(),
    )
    .unwrap()
    .state;
    let seen = |at| Observation {
        price_cents: 75_000,
        currency: Currency::Brl,
        in_stock: Some(true),
        observed_at: at,
    };
    let suspected =
        observe_with(&strict, Some(&first), &seen(t0() + MINUTE), t0() + MINUTE).unwrap();
    assert_eq!(suspected.kind, ObservationKind::Suspected);
    let confirmed = observe_with(
        &strict,
        Some(&suspected.state),
        &seen(t0() + 31 * MINUTE),
        t0() + 31 * MINUTE,
    )
    .unwrap();
    assert_eq!(confirmed.kind, ObservationKind::Resolved);
    // O mesmo preço não é suspeito no limiar provisório (queda de 25%).
    assert_eq!(
        observe(Some(&first), &seen(t0() + MINUTE), t0() + MINUTE)
            .unwrap()
            .kind,
        ObservationKind::Changed
    );
}

// ---- Validade pela origem (RF-02)

#[test]
fn an_official_price_expires_after_six_hours_and_a_manual_one_after_seven_days() {
    let mut official = PriceRecord::new(
        "cpu",
        "Loja",
        100_000,
        Currency::Brl,
        format_utc_micros(t0()),
        "feed",
    );
    official.origin = Some(OfferOrigin::Feed);
    official.in_stock = Some(true);
    let mut manual = official.clone();
    manual.origin = Some(OfferOrigin::Manual);
    manual.store = "Outra".to_owned();
    let catalog = Catalog::new(CatalogParts {
        components: vec![Component::new("cpu", ComponentType::Cpu, "CPU")],
        prices: vec![official.clone(), manual.clone()],
        ..CatalogParts::default()
    })
    .unwrap();
    assert_eq!(OFFICIAL_MAX_AGE_MICROS, 6 * MICROS_PER_HOUR);
    let six_hours = t0() + 6 * MICROS_PER_HOUR;
    assert!(!catalog.is_price_stale(&official, six_hours));
    assert!(catalog.is_price_stale(&official, six_hours + 1));
    assert!(!catalog.is_price_stale(&manual, six_hours + 1));
    assert!(catalog.is_price_stale(&manual, t0() + 7 * MICROS_PER_DAY + 1));
    // Na última hora de validade, o preço oficial já aparece como "a vencer".
    let report = catalog.price_report(t0() + 5 * MICROS_PER_HOUR + 1);
    assert_eq!((report.stale, report.expiring_soon), (0, 1));
}
