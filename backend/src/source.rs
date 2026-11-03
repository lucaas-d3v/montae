//! De onde vem o catálogo que a API serve (M3; RF-89, PT-03, CA-07).
//!
//! - **Arquivo** (sem `DATABASE_URL`): `data/catalog.json`, carregado uma vez na subida, como antes.
//! - **Banco** (com `DATABASE_URL`): o catálogo publicado (`montae_db::published`), mantido em memória.
//!   Cada requisição usa um único instantâneo do começo ao fim, então nenhuma resposta mistura dois
//!   estados. Enquanto houver tráfego, uma tarefa em segundo plano confere a revisão do catálogo a cada
//!   intervalo (60 s por padrão) e só recarrega quando ela muda. Sem tráfego, não consulta nada: o banco
//!   pode suspender (Neon), e `/health` nunca o acorda.
//! - **Queda segura:** banco fora do ar mantém o último catálogo carregado; a validade dos preços
//!   continua sendo julgada pelo relógio a cada busca, então dado velho sai das recomendações sozinho
//!   (RF-02). Se o banco nunca respondeu desde a subida, o catálogo fica indisponível (503 em `/health`),
//!   sem recorrer a um arquivo que poderia contradizer o banco.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use montae_db::PgPool;
use montae_db::history::{ComponentHistoryData, load_component_history};
use montae_db::published::{ComponentStatus, current_revision, load_published};
use montae_db::schema::{SchemaStatus, check_schema};

use crate::catalog::Catalog;
use crate::py::datetime::now_utc_micros;

/// Intervalo padrão entre verificações da revisão, com tráfego (P-02).
pub const DEFAULT_REFRESH: Duration = Duration::from_secs(60);
/// Enquanto nenhum catálogo foi carregado do banco, tenta de novo com este intervalo, com ou sem tráfego.
pub const RETRY_UNLOADED: Duration = Duration::from_secs(10);
/// Espera pela primeira carga antes de abrir a porta: a requisição que acordou o serviço já encontra o
/// catálogo, se o banco responder a tempo.
pub const STARTUP_WAIT: Duration = Duration::from_secs(20);
/// Históricos guardados em memória por revisão; além disso, o cache recomeça.
const HISTORY_CACHE_ENTRIES: usize = 512;

/// Um catálogo publicado, imutável, e o que a API sabe sobre ele.
#[derive(Debug)]
pub struct Snapshot {
    pub catalog: Catalog,
    /// Revisão do banco; `None` no modo arquivo e antes da primeira carga.
    pub version: Option<i64>,
    /// Componentes com histórico consultável, ativos e descontinuados; vazio no modo arquivo.
    pub components: HashMap<String, ComponentStatus>,
}

impl Snapshot {
    pub fn from_file(catalog: Catalog) -> Self {
        Self {
            catalog,
            version: None,
            components: HashMap::new(),
        }
    }
}

/// Situação da leitura do banco, como `/health` a mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseState {
    /// Ainda não houve resposta desde a subida.
    Starting,
    /// A última verificação deu certo.
    Ready,
    /// A última verificação falhou; o último catálogo carregado continua no ar.
    Unavailable,
    /// O banco não tem as migrações deste binário (ou elas diferem); ele não é lido.
    SchemaOutdated,
}

impl DatabaseState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Unavailable => "unavailable",
            Self::SchemaOutdated => "schema_outdated",
        }
    }
}

/// O que `/health` publica sobre o banco: nada que exponha host, usuário ou mensagem interna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseStatus {
    pub state: DatabaseState,
    /// Última verificação bem-sucedida, em microssegundos UTC.
    pub last_refresh_at: Option<i64>,
    pub refresh_every: Duration,
}

#[derive(Debug, Default)]
struct HistoryCache {
    version: Option<i64>,
    entries: HashMap<String, Arc<ComponentHistoryData>>,
}

/// Catálogo lido do banco, com troca atômica do instantâneo.
pub struct DatabaseCatalog {
    pool: PgPool,
    current: RwLock<Arc<Snapshot>>,
    status: Mutex<DatabaseStatus>,
    traffic: AtomicBool,
    history: Mutex<HistoryCache>,
}

/// Falha de uma verificação. A causa detalhada vai para o log; a resposta HTTP não a mostra.
#[derive(Debug)]
pub enum RefreshError {
    Schema(SchemaStatus),
    Database(montae_db::DbError),
}

impl std::fmt::Display for RefreshError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Schema(status) => write!(
                formatter,
                "esquema do banco incompatível com este binário: {status:?}; rode montae-db migrate"
            ),
            Self::Database(error) => write!(formatter, "{error}"),
        }
    }
}

impl DatabaseCatalog {
    /// Instantâneo inicial, antes de qualquer resposta do banco.
    fn new(pool: PgPool, refresh_every: Duration) -> Self {
        Self {
            pool,
            current: RwLock::new(Arc::new(Snapshot::from_file(Catalog::unavailable(
                "O banco de dados ainda não respondeu; o catálogo volta assim que ele responder.",
            )))),
            status: Mutex::new(DatabaseStatus {
                state: DatabaseState::Starting,
                last_refresh_at: None,
                refresh_every,
            }),
            traffic: AtomicBool::new(false),
            history: Mutex::new(HistoryCache::default()),
        }
    }

    /// Cria a fonte, espera a primeira carga por até `startup_wait` e deixa a verificação periódica
    /// rodando em segundo plano.
    pub async fn start(pool: PgPool, refresh_every: Duration, startup_wait: Duration) -> Arc<Self> {
        let source = Arc::new(Self::new(pool, refresh_every));
        match tokio::time::timeout(startup_wait, source.refresh()).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => tracing::error!("catálogo do banco indisponível na subida: {error}"),
            Err(_) => {
                source.set_state(DatabaseState::Unavailable);
                tracing::error!(
                    seconds = startup_wait.as_secs(),
                    "o banco não respondeu na subida; a API tenta de novo em segundo plano"
                );
            }
        }
        tokio::spawn(Arc::clone(&source).run());
        source
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(
            &self
                .current
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    pub fn status(&self) -> DatabaseStatus {
        *self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Uma requisição de produto chegou: a próxima verificação vai ao banco. `/health` não chama isto.
    pub fn mark_traffic(&self) {
        self.traffic.store(true, Ordering::Relaxed);
    }

    fn set_state(&self, state: DatabaseState) {
        let mut status = self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        status.state = state;
        if state == DatabaseState::Ready {
            status.last_refresh_at = Some(now_utc_micros());
        }
    }

    async fn run(self: Arc<Self>) {
        loop {
            let loaded = self.snapshot().version.is_some();
            let wait = if loaded {
                self.status().refresh_every
            } else {
                RETRY_UNLOADED.min(self.status().refresh_every)
            };
            tokio::time::sleep(wait).await;
            // Sem tráfego desde a última volta, nada a fazer: o catálogo em memória continua valendo.
            if (self.snapshot().version.is_none() || self.traffic.swap(false, Ordering::Relaxed))
                && let Err(error) = self.refresh().await
            {
                tracing::warn!("verificação do catálogo no banco falhou: {error}");
            }
        }
    }

    /// Confere a revisão e recarrega o catálogo se ela mudou. Devolve se houve troca.
    pub async fn refresh(&self) -> Result<bool, RefreshError> {
        let result = self.try_refresh().await;
        match &result {
            Ok(_) => self.set_state(DatabaseState::Ready),
            Err(RefreshError::Schema(_)) => self.set_state(DatabaseState::SchemaOutdated),
            Err(RefreshError::Database(_)) => self.set_state(DatabaseState::Unavailable),
        }
        result
    }

    async fn try_refresh(&self) -> Result<bool, RefreshError> {
        let loaded = self.snapshot().version;
        if let Some(version) = loaded {
            let revision = current_revision(&self.pool)
                .await
                .map_err(RefreshError::Database)?;
            if revision == version {
                return Ok(false);
            }
        }
        let schema = check_schema(&self.pool)
            .await
            .map_err(RefreshError::Database)?;
        if !schema.is_usable() {
            return Err(RefreshError::Schema(schema));
        }
        let published = load_published(&self.pool)
            .await
            .map_err(RefreshError::Database)?;
        tracing::info!(
            revision = published.revision,
            components = published.catalog.components.len(),
            prices = published.catalog.prices.len(),
            "catálogo carregado do banco"
        );
        let snapshot = Arc::new(Snapshot {
            catalog: published.catalog,
            version: Some(published.revision),
            components: published.components,
        });
        *self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = snapshot;
        Ok(true)
    }

    /// Histórico de um componente, guardado em memória enquanto a revisão do catálogo não muda: visitas
    /// repetidas não voltam ao banco.
    pub async fn history(
        &self,
        component_id: &str,
        version: i64,
    ) -> Result<Option<Arc<ComponentHistoryData>>, montae_db::DbError> {
        {
            let cache = self
                .history
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if cache.version == Some(version)
                && let Some(found) = cache.entries.get(component_id)
            {
                return Ok(Some(Arc::clone(found)));
            }
        }
        let Some(loaded) = load_component_history(&self.pool, component_id).await? else {
            return Ok(None);
        };
        let loaded = Arc::new(loaded);
        let mut cache = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if cache.version != Some(version) || cache.entries.len() >= HISTORY_CACHE_ENTRIES {
            cache.entries.clear();
            cache.version = Some(version);
        }
        cache
            .entries
            .insert(component_id.to_owned(), Arc::clone(&loaded));
        Ok(Some(loaded))
    }
}

/// A fonte do catálogo de uma instância da API.
#[derive(Clone)]
pub enum CatalogSource {
    File(Arc<Snapshot>),
    Database(Arc<DatabaseCatalog>),
}

impl CatalogSource {
    pub fn file(catalog: Catalog) -> Self {
        Self::File(Arc::new(Snapshot::from_file(catalog)))
    }

    /// O instantâneo que a requisição inteira deve usar.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        match self {
            Self::File(snapshot) => Arc::clone(snapshot),
            Self::Database(database) => database.snapshot(),
        }
    }

    pub fn mark_traffic(&self) {
        if let Self::Database(database) = self {
            database.mark_traffic();
        }
    }

    pub const fn kind(&self) -> &'static str {
        match self {
            Self::File(_) => "file",
            Self::Database(_) => "database",
        }
    }

    pub fn database(&self) -> Option<&Arc<DatabaseCatalog>> {
        match self {
            Self::File(_) => None,
            Self::Database(database) => Some(database),
        }
    }
}
