//! Situação de uma loja ao longo das tentativas de coleta (RF-09, RF-37, RF-38, RF-40, RF-81, RF-83).
//!
//! ```text
//! ACTIVE ──falha──► DEGRADED ──3ª falha seguida──► SUSPENDED ──sucesso──► RECOVERING ──nada pendente──► ACTIVE
//!   ▲                  │ sucesso                                              (revalida oferta a oferta)
//!   └──────────────────┘
//! ```
//!
//! A fila, o lease e a cadência das novas tentativas são do worker (M4; C-01, C-14 e C-15 seguem
//! pendentes). Aqui fica só o que cada resultado de tentativa faz com a loja.

use serde::Serialize;

use crate::domain::enums::string_enum;

/// Falhas seguidas que suspendem a loja e todas as suas ofertas (RF-37, RF-81).
pub const FAILURES_TO_SUSPEND: u32 = 3;

string_enum!(
    /// Mesmos valores da coluna `stores.status`.
    StoreStatus {
        Active => "active",
        Degraded => "degraded",
        Suspended => "suspended",
        Recovering => "recovering",
    }
);

string_enum!(
    /// Resultado de uma tentativa de coleta; mesmos valores de `store_attempts.outcome`, menos `running`.
    AttemptOutcome {
        Success => "success",
        Failure => "failure",
        Timeout => "timeout",
        Interrupted => "interrupted",
    }
);

/// Estado gravado de uma loja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreState {
    pub status: StoreStatus,
    pub consecutive_failures: u32,
    /// Início da suspensão em vigor; só existe em `Suspended`.
    pub suspended_at: Option<i64>,
    /// Ofertas verificadas até este instante aguardam nova validação (RF-39); só existe em `Recovering`.
    pub revalidation_cutoff: Option<i64>,
    pub last_success_at: Option<i64>,
}

impl StoreState {
    /// Loja nova ou saudável, sem falhas.
    pub const ACTIVE: Self = Self {
        status: StoreStatus::Active,
        consecutive_failures: 0,
        suspended_at: None,
        revalidation_cutoff: None,
        last_success_at: None,
    };
}

/// Estado da loja depois de uma tentativa terminada em `at`.
///
/// - `Interrupted` não conta: a causa foi o worker, não a loja (ARCHITECTURE.md, seção 7).
/// - Sucesso zera as falhas. Uma loja suspensa passa a `Recovering`, e as ofertas verificadas antes da
///   suspensão aguardam validação individual (RF-38, RF-39).
/// - `Failure` e `Timeout` contam como falha; a terceira seguida suspende (RF-37). Uma nova suspensão
///   descarta a revalidação em curso: a loja caiu de novo.
pub fn after_attempt(state: &StoreState, outcome: AttemptOutcome, at: i64) -> StoreState {
    match outcome {
        AttemptOutcome::Interrupted => *state,
        AttemptOutcome::Success => match state.status {
            StoreStatus::Suspended => StoreState {
                status: StoreStatus::Recovering,
                consecutive_failures: 0,
                suspended_at: None,
                revalidation_cutoff: state.suspended_at,
                last_success_at: Some(at),
            },
            StoreStatus::Recovering => StoreState {
                consecutive_failures: 0,
                last_success_at: Some(at),
                ..*state
            },
            StoreStatus::Active | StoreStatus::Degraded => StoreState {
                last_success_at: Some(at),
                ..StoreState::ACTIVE
            },
        },
        AttemptOutcome::Failure | AttemptOutcome::Timeout => {
            let failures = state.consecutive_failures.saturating_add(1);
            match state.status {
                StoreStatus::Suspended => StoreState {
                    consecutive_failures: failures,
                    ..*state
                },
                _ if failures >= FAILURES_TO_SUSPEND => StoreState {
                    status: StoreStatus::Suspended,
                    consecutive_failures: failures,
                    suspended_at: Some(at),
                    revalidation_cutoff: None,
                    last_success_at: state.last_success_at,
                },
                StoreStatus::Recovering => StoreState {
                    consecutive_failures: failures,
                    ..*state
                },
                StoreStatus::Active | StoreStatus::Degraded => StoreState {
                    status: StoreStatus::Degraded,
                    consecutive_failures: failures,
                    ..*state
                },
            }
        }
    }
}

/// Uma loja em recuperação volta a `Active` quando nenhuma oferta aguarda validação (RF-40). Enquanto
/// houver pendentes, ela continua em recuperação, e as aprovadas já estão publicadas.
pub fn after_revalidation(state: &StoreState, pending_offers: usize) -> StoreState {
    if state.status == StoreStatus::Recovering && pending_offers == 0 {
        StoreState {
            status: StoreStatus::Active,
            revalidation_cutoff: None,
            ..*state
        }
    } else {
        *state
    }
}
