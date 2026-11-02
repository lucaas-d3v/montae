//! PostgreSQL do Montaê (RF-72): esquema, migrações, importação e exportação do catálogo.
//!
//! Até M3 a API não lê daqui: a produção continua servindo `data/catalog.json`.

use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migrator};

/// Migrações versionadas em `migrations/`, embutidas no binário.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Aplica as migrações pendentes. Repetir não muda nada.
pub async fn migrate(pool: &PgPool) -> Result<(), MigrateError> {
    MIGRATOR.run(pool).await
}

pub mod export;
pub mod import;
pub mod probe;

use std::fmt;

/// Falha ao ler ou gravar o catálogo no banco.
#[derive(Debug)]
pub enum DbError {
    Sqlx(sqlx::Error),
    Migrate(MigrateError),
    /// O conteúdo não pode ser importado ou exportado como pedido; a mensagem explica.
    Catalog(String),
}

impl fmt::Display for DbError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlx(error) => write!(formatter, "erro do banco: {error}"),
            Self::Migrate(error) => write!(formatter, "erro de migração: {error}"),
            Self::Catalog(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for DbError {}

impl From<sqlx::Error> for DbError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sqlx(error)
    }
}

impl From<MigrateError> for DbError {
    fn from(error: MigrateError) -> Self {
        Self::Migrate(error)
    }
}

use time::{Date, Month, OffsetDateTime, UtcOffset};

/// Instante a partir de microssegundos UTC, como o núcleo calcula as datas do catálogo.
pub(crate) fn instant(micros: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(micros) * 1_000).ok()
}

/// Instante em UTC no formato do catálogo: `2026-11-01T13:45:17Z`, com microssegundos só quando houver.
pub(crate) fn time_text(at: OffsetDateTime) -> String {
    let at = at.to_offset(UtcOffset::UTC);
    let base = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    );
    match at.microsecond() {
        0 => format!("{base}Z"),
        micros => format!("{base}.{micros:06}Z"),
    }
}

/// Data no formato do catálogo: `2026-10-27`.
pub(crate) fn date_text(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// `YYYY-MM-DD`, o único formato de data que o carregador aceita.
pub(crate) fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()
}
