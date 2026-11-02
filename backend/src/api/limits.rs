//! Limite de buscas simultâneas.
//!
//! Cada busca avalia até 50.000 combinações e ocupa dezenas de MB. Sem limite, poucas dezenas de
//! pedidos simultâneos esgotam a memória de uma instância pequena.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Buscas executadas ao mesmo tempo. Medido em `docs/process/ATUALIZACAO_PRECOS.md`, seção de carga.
pub const DEFAULT_MAX_CONCURRENT_SEARCHES: usize = 4;
/// Pedidos aguardando na fila, por busca em execução.
const WAITING_PER_SEARCH: usize = 8;
/// Abaixo dos 30 s do cliente, para que ele receba o motivo em vez de um tempo esgotado.
const DEFAULT_MAX_WAIT: Duration = Duration::from_secs(10);

/// Vagas de busca com fila limitada. Clonar compartilha as mesmas vagas.
#[derive(Clone)]
pub struct SearchLimiter {
    admission: Arc<Semaphore>,
    running: Arc<Semaphore>,
    max_wait: Duration,
}

/// Enquanto existir, mantém ocupada uma vaga de busca.
pub struct SearchPermit {
    _admission: OwnedSemaphorePermit,
    _running: OwnedSemaphorePermit,
}

impl SearchLimiter {
    pub fn new(max_concurrent: usize, max_waiting: usize, max_wait: Duration) -> Self {
        Self {
            admission: Arc::new(Semaphore::new(max_concurrent + max_waiting)),
            running: Arc::new(Semaphore::new(max_concurrent)),
            max_wait,
        }
    }

    pub fn with_capacity(max_concurrent: usize) -> Self {
        Self::new(
            max_concurrent,
            max_concurrent * WAITING_PER_SEARCH,
            DEFAULT_MAX_WAIT,
        )
    }

    /// Espera por uma vaga. `None` quando a fila está cheia ou o prazo de espera acabou.
    pub async fn acquire(&self) -> Option<SearchPermit> {
        let admission = Arc::clone(&self.admission).try_acquire_owned().ok()?;
        let running =
            tokio::time::timeout(self.max_wait, Arc::clone(&self.running).acquire_owned())
                .await
                .ok()?
                .ok()?;
        Some(SearchPermit {
            _admission: admission,
            _running: running,
        })
    }
}

impl Default for SearchLimiter {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_MAX_CONCURRENT_SEARCHES)
    }
}
