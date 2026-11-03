//! Conferência do esquema antes de usar o banco: a API só lê, nunca migra (`docs/DEPLOY_RENDER.md`).
//!
//! Ordem segura de publicação: migrar primeiro (`montae-db migrate`), depois trocar o binário. As migrações
//! só acrescentam, então o binário anterior continua funcionando com o esquema novo. O contrário não: um
//! binário novo num banco sem as migrações dele não tem as colunas que lê, e por isso recusa o banco em vez
//! de falhar no meio de uma leitura.

use sqlx::PgPool;

use crate::{DbError, MIGRATOR};

/// Situação das migrações do banco em relação às embutidas neste binário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaStatus {
    /// Todas as migrações conhecidas aplicadas, com o mesmo conteúdo.
    Current,
    /// Há migrações mais novas que este binário: ele continua lendo o que conhece.
    Ahead { unknown: Vec<i64> },
    /// Faltam migrações: o banco precisa de `montae-db migrate` antes de ser usado.
    Behind { pending: Vec<i64> },
    /// Uma migração aplicada difere do arquivo, ou falhou pela metade: não use o banco.
    Mismatch { versions: Vec<i64> },
}

impl SchemaStatus {
    /// Se este binário pode ler o banco.
    pub const fn is_usable(&self) -> bool {
        matches!(self, Self::Current | Self::Ahead { .. })
    }
}

/// Compara `_sqlx_migrations` com as migrações embutidas, sem escrever nada.
pub async fn check_schema(pool: &PgPool) -> Result<SchemaStatus, DbError> {
    let exists: bool =
        sqlx::query_scalar!(r#"SELECT to_regclass('_sqlx_migrations') IS NOT NULL AS "exists!""#)
            .fetch_one(pool)
            .await?;
    let applied: Vec<(i64, Vec<u8>, bool)> = if exists {
        sqlx::query_as("SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(pool)
            .await?
    } else {
        Vec::new()
    };
    // Migração que falhou pela metade não é confiável, conhecida ou não.
    let mut mismatched: Vec<i64> = applied
        .iter()
        .filter(|(_, _, success)| !success)
        .map(|(version, _, _)| *version)
        .collect();
    let mut pending = Vec::new();
    for migration in MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
    {
        match applied
            .iter()
            .find(|(version, _, _)| *version == migration.version)
        {
            None => pending.push(migration.version),
            Some((_, checksum, true)) if checksum.as_slice() != &*migration.checksum => {
                mismatched.push(migration.version);
            }
            Some(_) => {}
        }
    }
    if !mismatched.is_empty() {
        mismatched.sort_unstable();
        return Ok(SchemaStatus::Mismatch {
            versions: mismatched,
        });
    }
    if !pending.is_empty() {
        return Ok(SchemaStatus::Behind { pending });
    }
    let unknown: Vec<i64> = applied
        .iter()
        .map(|(version, _, _)| *version)
        .filter(|version| !MIGRATOR.version_exists(*version))
        .collect();
    Ok(if unknown.is_empty() {
        SchemaStatus::Current
    } else {
        SchemaStatus::Ahead { unknown }
    })
}
