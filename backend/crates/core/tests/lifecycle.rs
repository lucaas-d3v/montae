//! Ciclo de vida das ofertas e das lojas: cada linha da precedência e cada regra de observação tem um
//! caso, com relógio explícito (ARCHITECTURE.md, seção 13).

use montae_core::domain::enums::Currency;
use montae_core::domain::price::{format_utc_micros, parse_utc_micros};
use montae_core::lifecycle::MICROS_PER_HOUR;
use montae_core::lifecycle::offer::{
    CLOCK_SKEW_MICROS, EffectiveStatus, Observation, ObservationError, ObservationKind,
    ObservationOutcome, OfferEvent, OfferEventKind, OfferState, OfferStatus, PricePoint,
    SUSPECT_CONFIRMATIONS, StatusReason, SuspectPrice, effective_status, is_suspect, observe,
    restore, withdraw,
};
use montae_core::lifecycle::store::{
    AttemptOutcome, FAILURES_TO_SUSPEND, StoreState, StoreStatus, after_attempt, after_revalidation,
};

fn at(text: &str) -> i64 {
    parse_utc_micros(text).unwrap()
}

const T0: &str = "2026-11-01T10:00:00Z";

fn t(hours: i64) -> i64 {
    at(T0) + hours * MICROS_PER_HOUR
}

fn seen(price_cents: u64, in_stock: Option<bool>, observed_at: i64) -> Observation {
    Observation {
        price_cents,
        currency: Currency::Brl,
        in_stock,
        observed_at,
    }
}

/// Aplica com o relógio no próprio instante da observação.
fn apply(current: Option<&OfferState>, observation: Observation) -> ObservationOutcome {
    observe(current, &observation, observation.observed_at).unwrap()
}

/// Oferta já registrada a R$ 1.000,00, em estoque, verificada em `t(0)`.
fn listed() -> OfferState {
    apply(None, seen(100_000, Some(true), t(0))).state
}

fn event(kind: OfferEventKind, price_cents: Option<u64>, at: i64) -> OfferEvent {
    OfferEvent {
        kind,
        price_cents,
        at,
    }
}

fn point(price_cents: u64, at: i64) -> Option<PricePoint> {
    Some(PricePoint { price_cents, at })
}

// ---- Primeira observação

#[test]
fn a_new_offer_starts_the_chart_unless_it_is_sold_out() {
    let available = apply(None, seen(100_000, Some(true), t(0)));
    assert_eq!(available.kind, ObservationKind::New);
    assert_eq!(available.price_point, point(100_000, t(0)));
    assert!(available.events.is_empty());

    // Estoque desconhecido não interrompe a linha, mas continua desconhecido (RF-03).
    let unknown = apply(None, seen(100_000, None, t(0)));
    assert_eq!(unknown.price_point, point(100_000, t(0)));
    assert_eq!(unknown.state.in_stock, None);

    let sold_out = apply(None, seen(100_000, Some(false), t(0)));
    assert_eq!(sold_out.price_point, None);
    assert_eq!(sold_out.state.in_stock, Some(false));
}

// ---- RF-27 e RF-28: ponto só quando o preço muda

#[test]
fn the_same_price_again_only_moves_the_verification() {
    let outcome = apply(Some(&listed()), seen(100_000, Some(true), t(3)));
    assert_eq!(outcome.kind, ObservationKind::Unchanged);
    assert_eq!(outcome.state.verified_at, t(3));
    assert_eq!(outcome.state.checked_at, t(3));
    assert_eq!(outcome.price_point, None);
    assert!(outcome.events.is_empty());
}

#[test]
fn a_price_change_records_an_event_and_a_point() {
    let outcome = apply(Some(&listed()), seen(95_000, Some(true), t(2)));
    assert_eq!(outcome.kind, ObservationKind::Changed);
    assert_eq!(outcome.state.price_cents, 95_000);
    assert_eq!(
        outcome.events,
        [event(OfferEventKind::PriceChanged, Some(95_000), t(2))]
    );
    assert_eq!(outcome.price_point, point(95_000, t(2)));
}

// ---- RF-29 e RF-30: indisponibilidade interrompe a linha; a volta a retoma

#[test]
fn selling_out_interrupts_the_line_without_a_price() {
    let outcome = apply(Some(&listed()), seen(100_000, Some(false), t(1)));
    assert_eq!(outcome.kind, ObservationKind::Changed);
    assert_eq!(
        outcome.events,
        [event(OfferEventKind::BecameUnavailable, None, t(1))]
    );
    assert_eq!(outcome.price_point, None);
    // O dado aceito continua sendo o da página: esgotado, com o preço exibido.
    assert_eq!(outcome.state.in_stock, Some(false));
    assert_eq!(outcome.state.verified_at, t(1));
}

#[test]
fn a_price_change_while_sold_out_is_logged_but_does_not_draw() {
    let sold_out = apply(Some(&listed()), seen(100_000, Some(false), t(1))).state;
    let outcome = apply(Some(&sold_out), seen(90_000, Some(false), t(2)));
    assert_eq!(
        outcome.events,
        [event(OfferEventKind::PriceChanged, Some(90_000), t(2))]
    );
    assert_eq!(outcome.price_point, None);
}

#[test]
fn coming_back_resumes_the_line_even_at_the_same_price() {
    let sold_out = apply(Some(&listed()), seen(100_000, Some(false), t(1))).state;
    let back = apply(Some(&sold_out), seen(100_000, Some(true), t(5)));
    assert_eq!(
        back.events,
        [event(OfferEventKind::BecameAvailable, Some(100_000), t(5))]
    );
    assert_eq!(back.price_point, point(100_000, t(5)));

    let back_cheaper = apply(Some(&sold_out), seen(80_000, Some(true), t(5)));
    assert_eq!(
        back_cheaper.events,
        [
            event(OfferEventKind::PriceChanged, Some(80_000), t(5)),
            event(OfferEventKind::BecameAvailable, Some(80_000), t(5)),
        ]
    );
    assert_eq!(back_cheaper.price_point, point(80_000, t(5)));
}

#[test]
fn unknown_stock_is_never_turned_into_available() {
    let unknown = apply(Some(&listed()), seen(100_000, None, t(1)));
    assert_eq!(
        unknown.events,
        [event(
            OfferEventKind::AvailabilityUnknown,
            Some(100_000),
            t(1)
        )]
    );
    assert_eq!(unknown.state.in_stock, None);
    // A linha já estava ligada e o preço não mudou: nenhum ponto novo.
    assert_eq!(unknown.price_point, None);

    // De esgotado para desconhecido, a linha volta com o preço, mas o estoque continua desconhecido.
    let sold_out = apply(Some(&listed()), seen(100_000, Some(false), t(1))).state;
    let after = apply(Some(&sold_out), seen(100_000, None, t(2)));
    assert_eq!(after.state.in_stock, None);
    assert_eq!(after.price_point, point(100_000, t(2)));
    assert_eq!(
        after.events,
        [event(
            OfferEventKind::AvailabilityUnknown,
            Some(100_000),
            t(2)
        )]
    );
}

// ---- Idempotência e dados inválidos

#[test]
fn an_older_or_repeated_observation_changes_nothing() {
    let current = apply(Some(&listed()), seen(95_000, Some(true), t(4))).state;
    let older = apply(Some(&current), seen(70_000, Some(false), t(2)));
    assert_eq!(older.kind, ObservationKind::Older);
    assert_eq!(older.state, current);
    assert!(older.events.is_empty() && older.price_point.is_none());

    let repeated = apply(Some(&current), seen(95_000, Some(true), t(4)));
    assert_eq!(repeated.kind, ObservationKind::Repeated);
    assert_eq!(repeated.state, current);
}

#[test]
fn the_same_instant_with_other_data_is_a_conflict() {
    let current = listed();
    for observation in [
        seen(99_000, Some(true), t(0)),
        seen(100_000, Some(false), t(0)),
        seen(100_000, None, t(0)),
    ] {
        assert_eq!(
            observe(Some(&current), &observation, t(1)),
            Err(ObservationError::Conflict)
        );
    }
}

#[test]
fn currency_never_changes_and_zero_is_not_a_price() {
    let mut observation = seen(100_000, Some(true), t(1));
    observation.currency = Currency::Usd;
    assert_eq!(
        observe(Some(&listed()), &observation, t(1)),
        Err(ObservationError::CurrencyChanged {
            from: Currency::Brl,
            to: Currency::Usd
        })
    );
    assert_eq!(
        observe(None, &seen(0, Some(true), t(1)), t(1)),
        Err(ObservationError::ZeroPrice)
    );
}

#[test]
fn an_observation_from_the_future_is_rejected() {
    let now = t(0);
    assert_eq!(
        observe(
            None,
            &seen(100_000, Some(true), now + CLOCK_SKEW_MICROS + 1),
            now
        ),
        Err(ObservationError::InFuture)
    );
    // Dentro da folga de relógio, vale.
    assert!(
        observe(
            None,
            &seen(100_000, Some(true), now + CLOCK_SKEW_MICROS),
            now
        )
        .is_ok()
    );
}

// ---- RF-17 a RF-19: preço suspeito (limiar provisório de C-05)

#[test]
fn the_suspect_threshold_is_a_halving_or_a_doubling() {
    assert!(is_suspect(100_000, 50_000));
    assert!(!is_suspect(100_000, 50_001));
    assert!(is_suspect(100_000, 200_000));
    assert!(!is_suspect(100_000, 199_999));
    assert!(!is_suspect(100_000, 100_000));
    assert!(is_suspect(3, 1));
}

#[test]
fn a_suspect_price_suspends_without_replacing_the_accepted_data() {
    let current = listed();
    let outcome = apply(Some(&current), seen(40_000, Some(true), t(1)));
    assert_eq!(outcome.kind, ObservationKind::Suspected);
    assert_eq!(
        outcome.events,
        [event(OfferEventKind::Suspected, Some(40_000), t(1))]
    );
    // P-03: o preço suspeito não entra na linha.
    assert_eq!(outcome.price_point, None);
    let state = outcome.state;
    assert_eq!(
        (state.price_cents, state.in_stock, state.verified_at),
        (100_000, Some(true), t(0))
    );
    assert_eq!(state.checked_at, t(1));
    assert_eq!(
        state.suspect,
        Some(SuspectPrice {
            price_cents: 40_000,
            since: t(1),
            checked_at: t(1),
            confirmations: 1
        })
    );
    assert_eq!(
        effective_status(&state, &StoreState::ACTIVE),
        EffectiveStatus {
            status: OfferStatus::Suspended,
            reason: Some(StatusReason::SuspectPrice)
        }
    );
}

#[test]
fn a_normal_price_after_a_suspicion_reactivates_the_offer() {
    let suspected = apply(Some(&listed()), seen(40_000, Some(true), t(1))).state;
    let outcome = apply(Some(&suspected), seen(98_000, Some(true), t(2)));
    assert_eq!(outcome.kind, ObservationKind::Resolved);
    assert_eq!(
        outcome.events,
        [
            event(OfferEventKind::Reactivated, Some(98_000), t(2)),
            event(OfferEventKind::PriceChanged, Some(98_000), t(2)),
        ]
    );
    assert_eq!(outcome.state.suspect, None);
    assert_eq!(outcome.price_point, point(98_000, t(2)));
    assert!(effective_status(&outcome.state, &StoreState::ACTIVE).is_published());
}

#[test]
fn a_suspect_price_confirmed_in_different_hours_becomes_the_new_normal() {
    assert_eq!(SUSPECT_CONFIRMATIONS, 3);
    let mut state = apply(Some(&listed()), seen(40_000, Some(true), t(1))).state;
    // Segunda verificação, 1 hora depois: continua suspensa (RF-18).
    let second = apply(Some(&state), seen(40_000, Some(true), t(2)));
    assert_eq!(second.kind, ObservationKind::Suspected);
    assert!(second.events.is_empty());
    assert_eq!(second.state.suspect.unwrap().confirmations, 2);
    state = second.state;
    // Terceira, mais 1 hora: vira o novo normal.
    let third = apply(Some(&state), seen(40_000, Some(true), t(3)));
    assert_eq!(third.kind, ObservationKind::Resolved);
    assert_eq!(
        third.events,
        [
            event(OfferEventKind::Reactivated, Some(40_000), t(3)),
            event(OfferEventKind::PriceChanged, Some(40_000), t(3)),
        ]
    );
    assert_eq!(third.state.price_cents, 40_000);
    assert_eq!(third.state.verified_at, t(3));
    assert_eq!(third.price_point, point(40_000, t(3)));
}

#[test]
fn a_recheck_before_one_hour_does_not_confirm() {
    let state = apply(Some(&listed()), seen(40_000, Some(true), t(1))).state;
    let early = apply(
        Some(&state),
        seen(40_000, Some(true), t(1) + MICROS_PER_HOUR - 1),
    );
    assert_eq!(early.kind, ObservationKind::Suspected);
    assert_eq!(early.state.suspect.unwrap().confirmations, 1);
    assert_eq!(early.state.checked_at, t(1) + MICROS_PER_HOUR - 1);
}

#[test]
fn another_suspect_price_restarts_the_confirmation() {
    let state = apply(Some(&listed()), seen(40_000, Some(true), t(1))).state;
    let state = apply(Some(&state), seen(40_000, Some(true), t(2))).state;
    let other = apply(Some(&state), seen(30_000, Some(true), t(3)));
    assert_eq!(other.kind, ObservationKind::Suspected);
    assert_eq!(
        other.events,
        [event(OfferEventKind::Suspected, Some(30_000), t(3))]
    );
    assert_eq!(
        other.state.suspect,
        Some(SuspectPrice {
            price_cents: 30_000,
            since: t(3),
            checked_at: t(3),
            confirmations: 1
        })
    );
}

#[test]
fn a_repeated_suspect_observation_is_idempotent() {
    let state = apply(Some(&listed()), seen(40_000, Some(true), t(1))).state;
    assert_eq!(
        apply(Some(&state), seen(40_000, Some(true), t(1))).kind,
        ObservationKind::Repeated
    );
    assert_eq!(
        observe(Some(&state), &seen(41_000, Some(true), t(1)), t(1)),
        Err(ObservationError::Conflict)
    );
}

// ---- RF-22: remoção preserva o histórico e a oferta pode voltar

#[test]
fn a_withdrawn_offer_keeps_its_data_and_can_come_back() {
    let current = listed();
    let removed = withdraw(&current, t(2)).unwrap();
    assert_eq!(removed.events, [event(OfferEventKind::Removed, None, t(2))]);
    assert_eq!(removed.state.removed_at, Some(t(2)));
    assert_eq!(removed.state.price_cents, current.price_cents);
    assert_eq!(
        effective_status(&removed.state, &StoreState::ACTIVE).status,
        OfferStatus::Removed
    );
    assert!(withdraw(&removed.state, t(3)).is_none());

    let back = apply(Some(&removed.state), seen(100_000, Some(true), t(5)));
    assert_eq!(back.kind, ObservationKind::Changed);
    assert_eq!(back.events, [event(OfferEventKind::Restored, None, t(5))]);
    // A linha tinha terminado na remoção: recomeça com o preço de volta.
    assert_eq!(back.price_point, point(100_000, t(5)));
    assert_eq!(back.state.removed_at, None);
}

#[test]
fn coming_back_is_always_recorded_after_leaving() {
    let removed = withdraw(&listed(), t(5)).unwrap().state;
    // Observação posterior à saída: a volta é no instante dela.
    let later = observe(Some(&removed), &seen(100_000, Some(true), t(6)), t(6)).unwrap();
    assert_eq!(later.events, [event(OfferEventKind::Restored, None, t(6))]);
    assert_eq!(later.price_point, point(100_000, t(6)));

    // Observação nova para a oferta, mas anterior à saída: a volta é agora, e o preço vale desde ela.
    let earlier = observe(Some(&removed), &seen(95_000, Some(true), t(3)), t(8)).unwrap();
    assert_eq!(
        earlier.events,
        [
            event(OfferEventKind::Restored, None, t(8)),
            event(OfferEventKind::PriceChanged, Some(95_000), t(3)),
        ]
    );
    assert_eq!(earlier.price_point, point(95_000, t(8)));
    assert_eq!(earlier.state.verified_at, t(3));

    // Sem verificação nova a oferta continua fora; `restore` a devolve sem mudar o dado aceito.
    let same = observe(Some(&removed), &seen(100_000, Some(true), t(0)), t(8)).unwrap();
    assert_eq!(same.kind, ObservationKind::Repeated);
    assert!(same.state.removed_at.is_some());
    let back = restore(&removed, t(8)).unwrap();
    assert_eq!(back.events, [event(OfferEventKind::Restored, None, t(8))]);
    assert_eq!(back.price_point, point(100_000, t(8)));
    assert_eq!(back.state.verified_at, t(0));
    assert_eq!(back.state.removed_at, None);
    assert!(restore(&listed(), t(8)).is_none());

    // Esgotada, volta sem linha (RF-29).
    let sold_out = apply(Some(&listed()), seen(100_000, Some(false), t(1))).state;
    let gone = withdraw(&sold_out, t(5)).unwrap().state;
    assert_eq!(restore(&gone, t(8)).unwrap().price_point, None);
}

// ---- Precedência da situação efetiva (P-01, PT-04)

fn store(status: StoreStatus) -> StoreState {
    StoreState {
        status,
        consecutive_failures: 0,
        suspended_at: (status == StoreStatus::Suspended).then(|| t(-10)),
        revalidation_cutoff: (status == StoreStatus::Recovering).then(|| t(-10)),
        last_success_at: None,
    }
}

#[test]
fn the_first_applicable_rule_wins() {
    let fresh = listed();
    let suspected = apply(Some(&fresh), seen(40_000, Some(true), t(1))).state;
    let removed = withdraw(&suspected, t(2)).unwrap().state;
    let mut before_cutoff = fresh;
    before_cutoff.verified_at = t(-11);
    before_cutoff.checked_at = t(-11);

    let cases = [
        // (oferta, loja, situação, motivo)
        (
            removed,
            StoreStatus::Suspended,
            OfferStatus::Removed,
            Some(StatusReason::Withdrawn),
        ),
        (
            suspected,
            StoreStatus::Suspended,
            OfferStatus::Suspended,
            Some(StatusReason::StoreSuspended),
        ),
        (
            fresh,
            StoreStatus::Suspended,
            OfferStatus::Suspended,
            Some(StatusReason::StoreSuspended),
        ),
        (
            suspected,
            StoreStatus::Recovering,
            OfferStatus::Suspended,
            Some(StatusReason::SuspectPrice),
        ),
        (
            before_cutoff,
            StoreStatus::Recovering,
            OfferStatus::PendingValidation,
            Some(StatusReason::StoreRecovering),
        ),
        (fresh, StoreStatus::Recovering, OfferStatus::Active, None),
        // Loja com 1 ou 2 falhas: o dado fica até vencer pelo relógio (P-01).
        (fresh, StoreStatus::Degraded, OfferStatus::Active, None),
        (
            before_cutoff,
            StoreStatus::Active,
            OfferStatus::Active,
            None,
        ),
    ];
    for (offer, store_status, status, reason) in cases {
        assert_eq!(
            effective_status(&offer, &store(store_status)),
            EffectiveStatus { status, reason },
            "{store_status:?}"
        );
    }
}

// ---- Loja: RF-37, RF-38, RF-40

#[test]
fn three_consecutive_failures_suspend_the_store() {
    assert_eq!(FAILURES_TO_SUSPEND, 3);
    let one = after_attempt(&StoreState::ACTIVE, AttemptOutcome::Failure, t(0));
    assert_eq!(
        (one.status, one.consecutive_failures),
        (StoreStatus::Degraded, 1)
    );
    let two = after_attempt(&one, AttemptOutcome::Timeout, t(2));
    assert_eq!(
        (two.status, two.consecutive_failures),
        (StoreStatus::Degraded, 2)
    );
    let three = after_attempt(&two, AttemptOutcome::Failure, t(4));
    assert_eq!(three.status, StoreStatus::Suspended);
    assert_eq!(three.suspended_at, Some(t(4)));
    // Mais falhas não mudam o início da suspensão.
    let four = after_attempt(&three, AttemptOutcome::Failure, t(6));
    assert_eq!(four.suspended_at, Some(t(4)));
    assert_eq!(four.consecutive_failures, 4);
}

#[test]
fn a_success_resets_failures_and_an_interruption_does_not_count() {
    let two = after_attempt(
        &after_attempt(&StoreState::ACTIVE, AttemptOutcome::Failure, t(0)),
        AttemptOutcome::Failure,
        t(1),
    );
    assert_eq!(after_attempt(&two, AttemptOutcome::Interrupted, t(2)), two);
    let healthy = after_attempt(&two, AttemptOutcome::Success, t(3));
    assert_eq!(
        healthy,
        StoreState {
            last_success_at: Some(t(3)),
            ..StoreState::ACTIVE
        }
    );
}

#[test]
fn a_suspended_store_that_answers_revalidates_offer_by_offer() {
    let suspended = StoreState {
        status: StoreStatus::Suspended,
        consecutive_failures: 3,
        suspended_at: Some(t(4)),
        revalidation_cutoff: None,
        last_success_at: Some(t(-1)),
    };
    let recovering = after_attempt(&suspended, AttemptOutcome::Success, t(8));
    assert_eq!(recovering.status, StoreStatus::Recovering);
    assert_eq!(recovering.revalidation_cutoff, Some(t(4)));
    assert_eq!(recovering.consecutive_failures, 0);

    // Oferta verificada antes da suspensão aguarda; verificada depois, volta (RF-39).
    let mut old = listed();
    old.verified_at = t(3);
    old.checked_at = t(3);
    assert_eq!(
        effective_status(&old, &recovering).status,
        OfferStatus::PendingValidation
    );
    let validated = apply(Some(&old), seen(100_000, Some(true), t(8))).state;
    assert!(effective_status(&validated, &recovering).is_published());

    // RF-40: com pendentes, segue em recuperação; sem pendentes, volta a ativa.
    assert_eq!(after_revalidation(&recovering, 2), recovering);
    let active = after_revalidation(&recovering, 0);
    assert_eq!(active.status, StoreStatus::Active);
    assert_eq!(active.revalidation_cutoff, None);
}

#[test]
fn a_store_that_falls_again_while_recovering_is_suspended_anew() {
    let recovering = StoreState {
        status: StoreStatus::Recovering,
        consecutive_failures: 0,
        suspended_at: None,
        revalidation_cutoff: Some(t(4)),
        last_success_at: Some(t(8)),
    };
    let mut state = recovering;
    for hour in [9, 10] {
        state = after_attempt(&state, AttemptOutcome::Failure, t(hour));
        assert_eq!(state.status, StoreStatus::Recovering);
    }
    let suspended = after_attempt(&state, AttemptOutcome::Failure, t(11));
    assert_eq!(suspended.status, StoreStatus::Suspended);
    assert_eq!(suspended.suspended_at, Some(t(11)));
    assert_eq!(suspended.revalidation_cutoff, None);
}

// ---- Propriedades sobre sequências geradas

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

#[test]
fn generated_sequences_keep_the_invariants() {
    for seed in 1..=300_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let prices = [100_000, 99_000, 101_000, 40_000, 250_000, 100_000, 60_000];
        let mut clock = t(0);
        let mut state: Option<OfferState> = None;
        for _ in 0..40 {
            clock += i64::try_from(rng.below(3)).unwrap() * MICROS_PER_HOUR / 2;
            if state.is_some() && rng.below(12) == 0 {
                if let Some(outcome) = withdraw(state.as_ref().unwrap(), clock) {
                    state = Some(outcome.state);
                }
                continue;
            }
            let observation = seen(
                prices[usize::try_from(rng.below(prices.len() as u64)).unwrap()],
                [Some(true), Some(false), None][usize::try_from(rng.below(3)).unwrap()],
                clock,
            );
            let Ok(outcome) = observe(state.as_ref(), &observation, clock) else {
                continue;
            };
            let next = outcome.state;
            // Um ponto do gráfico só tem preço aceito e nunca sai com a oferta esgotada (RF-29, P-03).
            if let Some(point) = outcome.price_point {
                assert_eq!(point.price_cents, next.price_cents, "semente {seed}");
                assert_ne!(next.in_stock, Some(false), "semente {seed}");
                assert!(next.suspect.is_none(), "semente {seed}");
            }
            for event in &outcome.events {
                if matches!(
                    event.kind,
                    OfferEventKind::BecameUnavailable | OfferEventKind::Removed
                ) {
                    assert_eq!(event.price_cents, None, "semente {seed}");
                }
                assert_eq!(event.at, clock, "semente {seed}");
            }
            // Oferta com suspeita nunca é publicada (CA-04).
            if next.suspect.is_some() {
                assert!(!effective_status(&next, &StoreState::ACTIVE).is_published());
            }
            assert!(next.checked_at >= next.verified_at, "semente {seed}");
            if let Some(previous) = state {
                assert!(next.checked_at >= previous.checked_at, "semente {seed}");
            }
            state = Some(next);
        }
    }
}

// ---- Datas

#[test]
fn instants_format_back_to_the_catalog_text() {
    for text in [
        "2026-11-01T13:45:17Z",
        "2026-10-25T17:52:00.123456Z",
        "1970-01-01T00:00:00Z",
        "2000-02-29T23:59:59Z",
        "1969-12-31T23:59:59.999999Z",
        "2400-12-31T00:00:00Z",
    ] {
        assert_eq!(format_utc_micros(at(text)), text);
    }
    assert_eq!(
        format_utc_micros(at("2026-11-01T10:45:17-03:00")),
        "2026-11-01T13:45:17Z"
    );
}
