//! Conversões informadas pelas redes de afiliados.
//!
//! O Montaê não vê a compra: ela acontece na loja. Conversão e comissão só existem quando a rede as
//! informa, e entram por um CSV de formato próprio montado a partir do relatório oficial da rede
//! (`docs/comercial/MEDICAO.md`). Nada aqui estima, deduz ou completa conversões a partir de cliques.
//!
//! Formato: cabeçalho fixo, uma conversão por linha, vírgula como separador, sem aspas.

use std::collections::HashSet;

use crate::domain::enums::{Currency, string_enum};
use crate::domain::price::parse_utc_micros;

use super::links::is_token;
use super::policy::{CommercialPolicy, ProgramStatus};

pub const CONVERSIONS_HEADER: &str =
    "program,network_ref,occurred_at,status,sale_cents,commission_cents,currency,click_ref";
/// Linhas por arquivo.
pub const MAX_CONVERSION_LINES: usize = 100_000;

string_enum!(
    /// Situação da comissão na rede. `Declined` cobre recusa e cancelamento.
    ConversionStatus {
        Pending => "pending",
        Approved => "approved",
        Declined => "declined",
    }
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    pub program: String,
    /// Identificador da transação no relatório da rede.
    pub network_ref: String,
    pub occurred_at_micros: i64,
    pub status: ConversionStatus,
    pub sale_cents: Option<u64>,
    pub commission_cents: Option<u64>,
    pub currency: Currency,
    pub click_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionError {
    /// Linha do arquivo, contando o cabeçalho como 1.
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ConversionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "linha {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ConversionError {}

fn is_network_ref(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn cents(value: &str) -> Result<Option<u64>, String> {
    if value.is_empty() {
        return Ok(None);
    }
    if !value.bytes().all(|byte| byte.is_ascii_digit()) || value.len() > 15 {
        return Err("valor em centavos deve ser um inteiro não negativo".to_owned());
    }
    value
        .parse()
        .map(Some)
        .map_err(|_| "valor em centavos fora do limite".to_owned())
}

/// Lê o CSV de conversões. O programa precisa existir na política e estar ou ter estado ativo
/// (`active` ou `suspended`): um programa em que o Montaê nunca entrou não tem conversão a importar.
pub fn parse_conversions(
    text: &str,
    policy: &CommercialPolicy,
) -> Result<Vec<Conversion>, ConversionError> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, header)) if header.trim_end_matches('\r') == CONVERSIONS_HEADER => {}
        _ => {
            return Err(ConversionError {
                line: 1,
                message: format!("o cabeçalho deve ser exatamente: {CONVERSIONS_HEADER}"),
            });
        }
    }
    let mut seen = HashSet::new();
    let mut conversions = Vec::new();
    for (index, line) in lines {
        let number = index + 1;
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if conversions.len() >= MAX_CONVERSION_LINES {
            return Err(ConversionError {
                line: number,
                message: format!("o arquivo aceita até {MAX_CONVERSION_LINES} conversões"),
            });
        }
        let conversion = parse_line(line, policy).map_err(|message| ConversionError {
            line: number,
            message,
        })?;
        if !seen.insert((conversion.program.clone(), conversion.network_ref.clone())) {
            return Err(ConversionError {
                line: number,
                message: "transação repetida no arquivo".to_owned(),
            });
        }
        conversions.push(conversion);
    }
    Ok(conversions)
}

fn parse_line(line: &str, policy: &CommercialPolicy) -> Result<Conversion, String> {
    if line.contains('"') {
        return Err("aspas não são aceitas".to_owned());
    }
    let fields: Vec<&str> = line.split(',').collect();
    let [
        program,
        network_ref,
        occurred_at,
        status,
        sale,
        commission,
        currency,
        click_ref,
    ] = fields[..]
    else {
        return Err(format!("a linha deve ter 8 campos, tem {}", fields.len()));
    };
    let Some(known) = policy.program(program) else {
        return Err(format!("programa fora da política: {program}"));
    };
    if !matches!(
        known.status,
        ProgramStatus::Active | ProgramStatus::Suspended
    ) {
        return Err(format!(
            "o Montaê não participa do programa {program} ({})",
            known.status.as_str()
        ));
    }
    if !is_network_ref(network_ref) {
        return Err("network_ref fora do formato".to_owned());
    }
    if !occurred_at.ends_with('Z') {
        return Err("occurred_at deve ser ISO 8601 em UTC (terminado em Z)".to_owned());
    }
    let Some(occurred_at_micros) = parse_utc_micros(occurred_at) else {
        return Err("occurred_at deve ser ISO 8601 em UTC (terminado em Z)".to_owned());
    };
    let Some(status) = ConversionStatus::parse(status) else {
        return Err("status deve ser pending, approved ou declined".to_owned());
    };
    let Some(currency) = Currency::parse(currency) else {
        return Err("currency deve ser BRL, USD ou EUR".to_owned());
    };
    if !click_ref.is_empty() && !is_token(click_ref) {
        return Err("click_ref fora do formato".to_owned());
    }
    Ok(Conversion {
        program: program.to_owned(),
        network_ref: network_ref.to_owned(),
        occurred_at_micros,
        status,
        sale_cents: cents(sale)?,
        commission_cents: cents(commission)?,
        currency,
        click_ref: (!click_ref.is_empty()).then(|| click_ref.to_owned()),
    })
}
