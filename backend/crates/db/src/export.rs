//! Exportação do catálogo publicado para o formato de `data/catalog.json`.
//!
//! Saem os componentes ativos e as ofertas publicadas (`crate::published`), na ordem do catálogo. Oferta
//! suspensa, aguardando validação ou fora do catálogo fica de fora, como na API: o arquivo exportado nunca
//! apresenta como válido o que o banco suspendeu. A cópia completa, com histórico e situação de cada
//! oferta, é o backup (`tools/db/backup.sh`).
//!
//! Datas saem em UTC (`Z`), com fração de segundo só quando houver: o banco guarda o instante, não o fuso
//! em que ele foi escrito. O catálogo versionado já usa esse formato, então ele volta byte a byte.

use montae_core::catalog::Catalog;
use sqlx::PgPool;

use crate::DbError;
use crate::published::load_published;

/// Lê o catálogo publicado numa transação só de leitura. Sem catálogo importado, é erro: exportar um
/// arquivo vazio apagaria o catálogo de quem o importasse.
pub async fn export_catalog(pool: &PgPool) -> Result<Catalog, DbError> {
    let published = load_published(pool).await?;
    if published.revision == 0 {
        return Err(DbError::Catalog(
            "o banco não tem catálogo importado; rode import-catalog antes".to_owned(),
        ));
    }
    Ok(published.catalog)
}
