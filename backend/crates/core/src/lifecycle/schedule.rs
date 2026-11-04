//! Quando cada loja volta a ser coletada e quanto tempo uma tentativa pode durar (RF-01, RF-76 a RF-80).
//!
//! Funções puras de (loja, resultado, fila, relógio). O worker grava o resultado em `stores.next_attempt_at`.
//!
//! **Provisório:** C-01 (o que "a cada hora" significa com lojas travadas), C-14 (intervalo mínimo entre
//! falhas contadas) e C-15 (cadências de nova tentativa) esperam a decisão do proprietário. Os valores de
//! [`SchedulePolicy::SPECIFIED`] seguem o texto da especificação e as recomendações provisórias dessas
//! decisões, e podem ser trocados por configuração do worker.

use super::MICROS_PER_HOUR;
use super::store::{AttemptOutcome, StoreState};

const MICROS_PER_MINUTE: i64 = 60_000_000;

/// Prazos da fila, em microssegundos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchedulePolicy {
    /// Intervalo entre coletas de uma loja saudável (RF-01).
    pub collect_every: i64,
    /// Limite de uma tentativa: passou disso, ela é interrompida e a loja vai para o fim da fila (RF-76).
    pub attempt_limit: i64,
    /// Limite estendido quando só restam uma ou duas lojas problemáticas na fila (RF-77).
    pub long_attempt_limit: i64,
    /// Lojas problemáticas na fila até as quais o limite estendido vale (RF-77: "uma ou duas").
    pub long_attempt_max_stores: usize,
    /// Depois de uma falha, com outras lojas na fila: a loja vai para o fim da fila. É também o intervalo
    /// mínimo entre duas falhas contadas (C-14, provisório: 15 min).
    pub retry_after: i64,
    /// Depois de uma falha, com a loja sozinha na fila: espera de cerca de 2 horas (RF-80).
    pub alone_retry_after: i64,
    /// Falhas seguidas a partir das quais a próxima tentativa fica para o dia seguinte (RF-80).
    pub failures_until_next_day: u32,
    /// "Próximo dia" (RF-80): 24 horas depois da falha, interpretação provisória.
    pub next_day: i64,
    /// Teto do backoff depois de tentativas que bateram no limite estendido (RF-78; C-15: 24 h).
    pub max_backoff: i64,
}

impl SchedulePolicy {
    pub const SPECIFIED: Self = Self {
        collect_every: MICROS_PER_HOUR,
        attempt_limit: MICROS_PER_HOUR,
        long_attempt_limit: 2 * MICROS_PER_HOUR,
        long_attempt_max_stores: 2,
        retry_after: 15 * MICROS_PER_MINUTE,
        alone_retry_after: 2 * MICROS_PER_HOUR,
        failures_until_next_day: 3,
        next_day: 24 * MICROS_PER_HOUR,
        max_backoff: 24 * MICROS_PER_HOUR,
    };
}

/// A fila no instante em que uma tentativa começa ou termina, sem contar a própria loja.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QueueView {
    /// Outras lojas vencidas, prontas para coleta.
    pub other_due: usize,
    /// Dessas, quantas estão saudáveis (sem falhas seguidas).
    pub other_due_healthy: usize,
}

impl QueueView {
    /// A loja está sozinha na fila (RF-80).
    pub const fn alone(self) -> bool {
        self.other_due == 0
    }
}

/// Uma loja é problemática quando a última tentativa dela falhou.
pub const fn is_problematic(store: &StoreState) -> bool {
    store.consecutive_failures > 0
}

/// Limite desta tentativa (RF-76, RF-77). O limite estendido é uma permissão: só vale para loja
/// problemática quando nenhuma loja saudável espera e há no máximo duas problemáticas na fila
/// (C-01, provisório). Assim, uma loja travada nunca segura as saudáveis além do limite normal.
pub fn attempt_limit(policy: &SchedulePolicy, store: &StoreState, queue: QueueView) -> i64 {
    let problematic_in_queue = 1 + queue.other_due.saturating_sub(queue.other_due_healthy);
    if is_problematic(store)
        && queue.other_due_healthy == 0
        && problematic_in_queue <= policy.long_attempt_max_stores
    {
        policy.long_attempt_limit
    } else {
        policy.attempt_limit
    }
}

/// O que aconteceu com a tentativa, para agendar a próxima.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finished {
    pub outcome: AttemptOutcome,
    /// A tentativa foi interrompida pelo limite estendido (RF-77, RF-78).
    pub hit_long_limit: bool,
    /// Quantas tentativas seguidas bateram no limite estendido, contando esta.
    pub long_limit_streak: u32,
    pub at: i64,
}

/// Instante da próxima tentativa. `store` é o estado já atualizado pela tentativa
/// (`store::after_attempt`).
///
/// - Sucesso: uma hora depois (RF-01). Uma loja em recuperação continua a cada hora, revalidando as
///   ofertas pendentes (RF-40).
/// - Interrompida pelo worker: na hora; não foi culpa da loja.
/// - Interrompida pelo limite estendido: backoff dinâmico, dobrando a partir de 2 horas a cada tentativa
///   longa seguida, até 24 horas (RF-78, C-15).
/// - Falha com 3 ou mais falhas seguidas: no dia seguinte (RF-80).
/// - Falha com a loja sozinha na fila: cerca de 2 horas depois (RF-80).
/// - Falha com outras lojas esperando: fim da fila, 15 minutos depois (RF-80; C-14).
pub fn next_attempt(
    policy: &SchedulePolicy,
    store: &StoreState,
    finished: Finished,
    queue: QueueView,
) -> i64 {
    let delay = match finished.outcome {
        AttemptOutcome::Success => policy.collect_every,
        AttemptOutcome::Interrupted => 0,
        AttemptOutcome::Failure | AttemptOutcome::Timeout => {
            if finished.hit_long_limit {
                let doublings = finished.long_limit_streak.saturating_sub(1).min(16);
                policy
                    .alone_retry_after
                    .saturating_mul(1_i64 << doublings)
                    .min(policy.max_backoff)
            } else if store.consecutive_failures >= policy.failures_until_next_day {
                policy.next_day
            } else if queue.alone() {
                policy.alone_retry_after
            } else {
                policy.retry_after
            }
        }
    };
    finished.at.saturating_add(delay)
}
