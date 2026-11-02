//! Relógio da API.
//!
//! Em produção é sempre o do sistema. O relógio fixo existe para os testes E2E: com ele, motor e tela
//! julgam a validade dos preços do catálogo versionado no mesmo instante, e o resultado não muda com a
//! data em que o teste roda. Só um binário compilado com a feature `e2e-clock` lê esse instante do
//! ambiente; as imagens de produção não ativam a feature.

use crate::py::datetime::now_utc_micros;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Clock {
    #[default]
    System,
    /// Instante UTC fixo, em microssegundos.
    Fixed(i64),
}

impl Clock {
    pub fn now_utc_micros(self) -> i64 {
        match self {
            Self::System => now_utc_micros(),
            Self::Fixed(at) => at,
        }
    }
}
