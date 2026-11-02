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
