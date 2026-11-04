//! Ciclo de vida das ofertas e das lojas, e histórico de preços, como funções puras de estado, evento e
//! relógio (ARCHITECTURE.md, seções 5 e 10). O banco grava o que estas funções decidem; nenhuma regra
//! fica na camada HTTP nem em SQL.
//!
//! Duas dimensões nunca se misturam (RF-03, PT-05):
//!
//! - a **situação** da oferta ([`offer::OfferStatus`]): se a informação pode ser publicada e recomendada;
//! - a **disponibilidade** (`in_stock`): confirmada, indisponível ou desconhecida.
//!
//! A validade pelo tempo (RF-02; 7 dias para a coleta manual, C-02) não é um estado gravado: o motor a
//! calcula pelo relógio a cada busca (`Catalog::is_price_stale`). Assim, uma oferta vence sozinha, mesmo
//! que ninguém volte a gravar nada.
//!
//! Instantes são microssegundos UTC, como no restante do núcleo.

pub mod collect;
pub mod history;
pub mod offer;
pub mod schedule;
pub mod store;

/// Microssegundos em uma hora.
pub const MICROS_PER_HOUR: i64 = 3_600_000_000;
