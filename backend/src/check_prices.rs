//! `montador-backend check-prices`: confere a idade e a disponibilidade dos preços de um catálogo.
//!
//! Códigos de saída: 0 sem pendência de prazo; 1 preço vencido, catálogo sem preços ou inutilizável;
//! 2 há preços a vencer em até [`PRICE_EXPIRY_WARNING_DAYS`] dias.

use std::fmt::Write as _;
use std::process::ExitCode;

use crate::catalog::loader::load_catalog_or_unavailable;
use crate::catalog::{Catalog, MICROS_PER_DAY, PRICE_EXPIRY_WARNING_DAYS, PriceState};
use crate::config::Config;
use crate::domain::enums::CatalogState;
use crate::domain::price::{PriceRecord, parse_utc_micros};
use crate::py::datetime::now_utc_micros;

const EXIT_OK: u8 = 0;
const EXIT_PROBLEM: u8 = 1;
const EXIT_WARNING: u8 = 2;

fn describe(price: &PriceRecord) -> String {
    format!(
        "{} ({}), observado em {}",
        price.component_id, price.store, price.last_updated_iso8601
    )
}

fn days_text(micros: i64) -> String {
    match micros / MICROS_PER_DAY {
        0 => "menos de 1 dia".to_owned(),
        1 => "1 dia".to_owned(),
        days => format!("{days} dias"),
    }
}

/// Texto do relatório e código de saída para o instante `now_utc_micros`.
pub fn report(catalog: &Catalog, now_utc_micros: i64) -> (String, u8) {
    let mut out = String::new();
    if catalog.state != CatalogState::Loaded {
        let explanation = catalog.explanation.as_deref().unwrap_or("sem explicação");
        let _ = writeln!(
            out,
            "Catálogo sem dados ({}): {explanation}",
            catalog.state.as_str()
        );
        return (out, EXIT_PROBLEM);
    }

    let summary = catalog.price_report(now_utc_micros);
    let _ = writeln!(
        out,
        "Catálogo: {} componentes, {} preços, recente até {} dias, máximo {} dias",
        catalog.components.len(),
        summary.total,
        catalog.fresh_price_days,
        catalog.max_price_age_days
    );
    let _ = writeln!(
        out,
        "Com aviso: {} · vencidos: {} · vencem em até {PRICE_EXPIRY_WARNING_DAYS} dias: {} · \
         indisponíveis: {} · sem informação de estoque: {}",
        summary.aging,
        summary.stale,
        summary.expiring_soon,
        summary.unavailable,
        summary.availability_unknown
    );

    let next = catalog
        .prices
        .iter()
        .filter(|price| !catalog.is_price_stale(price, now_utc_micros))
        .filter_map(|price| Some((catalog.price_time_left(price, now_utc_micros)?, price)))
        .min_by_key(|(left, _)| *left);
    if let Some((left, price)) = next {
        let _ = writeln!(
            out,
            "Próximo vencimento: em {}, {}",
            days_text(left),
            describe(price)
        );
    }

    for price in &catalog.prices {
        let left = catalog.price_time_left(price, now_utc_micros);
        if catalog.is_price_stale(price, now_utc_micros) {
            let _ = writeln!(out, "VENCIDO: {}", describe(price));
        } else if let Some(left) =
            left.filter(|&left| left <= PRICE_EXPIRY_WARNING_DAYS * MICROS_PER_DAY)
        {
            let _ = writeln!(out, "A VENCER em {}: {}", days_text(left), describe(price));
        }
        match price.in_stock {
            Some(true) => {}
            Some(false) => {
                let _ = writeln!(out, "INDISPONÍVEL: {}", describe(price));
            }
            None => {
                let _ = writeln!(out, "SEM INFORMAÇÃO DE ESTOQUE: {}", describe(price));
            }
        }
    }

    let code = match summary.state() {
        PriceState::Current | PriceState::Aging => EXIT_OK,
        PriceState::Expiring => EXIT_WARNING,
        PriceState::Stale | PriceState::NoPrices => EXIT_PROBLEM,
    };
    (out, code)
}

fn reference_time(args: &[String]) -> Result<i64, String> {
    match args {
        [] => Ok(now_utc_micros()),
        [flag, value] if flag == "--at" => parse_utc_micros(value).ok_or_else(|| {
            format!("--at precisa de uma data ISO 8601 com timezone, recebido {value:?}")
        }),
        _ => Err("uso: montador-backend check-prices [--at 2026-11-24T20:00:00Z]".to_owned()),
    }
}

/// Executa o subcomando. `args` não inclui o nome do subcomando.
pub fn run(args: &[String]) -> ExitCode {
    let result = reference_time(args).and_then(|now| {
        let config = Config::from_env()?;
        let catalog = load_catalog_or_unavailable(&config.catalog_path)
            .map_err(|error| format!("catálogo inválido: {error}"))?
            .with_price_windows(config.fresh_price_days, config.max_price_age_days)?;
        Ok(report(&catalog, now))
    });
    match result {
        Ok((text, code)) => {
            print!("{text}");
            ExitCode::from(code)
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(EXIT_PROBLEM)
        }
    }
}
