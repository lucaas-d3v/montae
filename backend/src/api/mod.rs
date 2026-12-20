//! Camada HTTP.

pub mod app;
pub mod cors;
pub mod dto;
pub mod errors;
pub mod offer;
pub mod recommend;
pub mod validation;

pub use app::{AppState, build_app, build_app_with_origins};
