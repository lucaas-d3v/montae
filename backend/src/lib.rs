//! Backend do Montaê: API HTTP de catálogo e recomendação de montagens de PC.
//!
//! As regras ficam em `montae_core`. Os módulos dele são reexportados aqui para que
//! `montador_backend::catalog`, `::domain` e os demais continuem valendo.
//!
//! Compatibilidade desconhecida nunca é tratada como compatibilidade confirmada.

pub mod api;
pub mod check_prices;
pub mod clock;
pub mod config;
pub mod source;

pub use montae_core::{catalog, compatibility, domain, lifecycle, mounting, py};
