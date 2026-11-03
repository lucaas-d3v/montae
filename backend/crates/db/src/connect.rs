//! Conexão reproduzível com o PostgreSQL: a mesma `DATABASE_URL` vale para o banco local, o Neon e o
//! Supabase (RF-73), com as proteções que valem para qualquer provedor.
//!
//! - **TLS obrigatório fora da máquina local.** Com `sslmode` ausente, o driver tenta TLS e, se falhar,
//!   segue sem cifrar; senha e dados passariam em claro. Um host remoto exige `sslmode=require` ou mais
//!   forte; `verify-full` também confere o certificado.
//! - **Sem o pooler do Supabase em modo transação** (porta 6543): ele não aceita prepared statements, que o
//!   sqlx usa em toda consulta. Use o modo sessão, porta 5432 (`docs/db/PROVEDOR_BANCO.md`).
//! - **Nenhuma conexão ociosa presa.** O pool fecha conexões paradas, para não impedir que o Neon suspenda a
//!   computação e não gastar a cota de conexões do Supabase.
//!
//! A URL nunca é registrada nem devolvida em mensagens de erro.

use std::str::FromStr;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};

/// Porta do pooler compartilhado do Supabase em modo transação.
const SUPABASE_TRANSACTION_PORT: u16 = 6543;

fn is_local(options: &PgConnectOptions) -> bool {
    if options.get_socket().is_some() {
        return true;
    }
    let host = options
        .get_host()
        .trim_start_matches('[')
        .trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// Opções de conexão a partir de `DATABASE_URL`, com `application_name` para identificar o processo no
/// servidor. Recusa a URL que exporia a conexão ou quebraria as consultas; a mensagem nunca repete a URL.
pub fn options_from_url(url: &str, application_name: &str) -> Result<PgConnectOptions, String> {
    let options = PgConnectOptions::from_str(url).map_err(|_| {
        "DATABASE_URL não é uma URL de conexão PostgreSQL válida (postgres://usuário:senha@host:porta/banco)"
            .to_owned()
    })?;
    if !is_local(&options)
        && matches!(
            options.get_ssl_mode(),
            PgSslMode::Disable | PgSslMode::Allow | PgSslMode::Prefer
        )
    {
        return Err(
            "DATABASE_URL aponta para um servidor remoto sem TLS obrigatório: acrescente sslmode=require \
             (ou verify-full) à URL"
                .to_owned(),
        );
    }
    if options
        .get_host()
        .to_ascii_lowercase()
        .ends_with(".pooler.supabase.com")
        && options.get_port() == SUPABASE_TRANSACTION_PORT
    {
        return Err(
            "DATABASE_URL usa o pooler do Supabase em modo transação (porta 6543), que não aceita prepared \
             statements: use o modo sessão, porta 5432"
                .to_owned(),
        );
    }
    Ok(match options.get_application_name() {
        Some(_) => options,
        None => options.application_name(application_name),
    })
}

/// Limites do pool de um processo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolLimits {
    pub max_connections: u32,
    /// Espera por uma conexão, incluindo abrir uma nova.
    pub acquire_timeout: Duration,
    /// Conexão parada é fechada depois disso.
    pub idle_timeout: Duration,
}

impl PoolLimits {
    /// API: lê o catálogo e o histórico; duas conexões bastam e cabem em qualquer plano gratuito.
    pub const API: Self = Self {
        max_connections: 2,
        acquire_timeout: Duration::from_secs(10),
        idle_timeout: Duration::from_secs(60),
    };
    /// Ferramentas de linha de comando: importação, exportação e migração.
    pub const TOOL: Self = Self {
        max_connections: 2,
        acquire_timeout: Duration::from_secs(30),
        idle_timeout: Duration::from_secs(60),
    };
}

/// Pool que só conecta no primeiro uso: um banco fora do ar não impede o processo de iniciar.
pub fn lazy_pool(options: PgConnectOptions, limits: PoolLimits) -> PgPool {
    PgPoolOptions::new()
        .max_connections(limits.max_connections)
        .min_connections(0)
        .acquire_timeout(limits.acquire_timeout)
        .idle_timeout(Some(limits.idle_timeout))
        .max_lifetime(Some(Duration::from_secs(30 * 60)))
        .connect_lazy_with(options)
}
