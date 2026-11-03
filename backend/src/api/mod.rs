//! Camada HTTP.

pub mod app;
pub mod cors;
pub mod dto;
pub mod errors;
pub mod history;
pub mod limits;
pub mod recommend;
pub mod validation;

pub use app::{
    AppState, build_app, build_app_with_clock, build_app_with_limiter, build_app_with_origins,
    build_app_with_source,
};
