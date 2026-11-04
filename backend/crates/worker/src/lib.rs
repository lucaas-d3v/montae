//! Worker de coleta do Montaê (M4; RF-74): processo separado da API, que coleta as lojas uma por vez a
//! partir de uma fila persistente no PostgreSQL e grava cada observação pelas regras de
//! `montae_core::lifecycle`.
//!
//! Não carrega axum nem nada da API. Não há fonte autorizada em 03/11/2026: o registro de produção está
//! vazio, e o worker termina sem coletar nada até uma integração oficial ser aprovada (M8).

pub mod adapter;
pub mod worker;
