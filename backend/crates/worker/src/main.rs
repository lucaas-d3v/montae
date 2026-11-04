//! `montae-worker`: coleta automática, separada da API (RF-74).
//!
//! A conexão vem de `DATABASE_URL` e nunca é impressa. Para o worker, use a conexão direta ou o modo sessão
//! do pooler: a trava global é de sessão e não funciona no modo transação.

use std::process::ExitCode;
use std::time::Duration;

use montae_core::domain::price::format_utc_micros;
use montae_core::lifecycle::offer::SuspectPolicy;
use montae_db::connect::{PoolLimits, lazy_pool, options_from_url};
use montae_db::queue::{QueueReport, assign_adapter, queue_report};
use montae_db::schema::check_schema;
use montae_worker::adapter::Registry;
use montae_worker::worker::{CycleOutcome, Worker, WorkerConfig};
use tracing_subscriber::EnvFilter;

const USAGE: &str = "uso: montae-worker <comando>

  run                        um ciclo: coleta as lojas vencidas, uma por vez, e sai (para agendador)
  serve                      ciclos contínuos até SIGTERM ou Ctrl+C
  status                     fila, lojas e worker; sai com 1 se a fila estiver atrasada ou o worker parado
  adapters                   adaptadores autorizados neste binário
  assign <loja> <adaptador>  liga a coleta automática da loja (só adaptador autorizado)
  assign <loja> none         desliga a coleta automática da loja

A conexão vem de DATABASE_URL. Limiar provisório de preço suspeito (C-05): MONTAE_SUSPECT_DROP_PERCENT,
MONTAE_SUSPECT_RISE_PERCENT, MONTAE_SUSPECT_CONFIRMATIONS e MONTAE_SUSPECT_RECHECK_MINUTES.";

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn number<T: std::str::FromStr>(name: &str, default: T) -> Result<T, String> {
    match env(name) {
        None => Ok(default),
        Some(raw) => raw
            .parse()
            .map_err(|_| format!("{name} deve ser um número: {raw:?}")),
    }
}

/// Limiar de preço suspeito: o provisório de C-05, salvo configuração explícita.
fn suspect_policy() -> Result<SuspectPolicy, String> {
    let base = SuspectPolicy::PROVISIONAL;
    SuspectPolicy {
        drop_percent: number("MONTAE_SUSPECT_DROP_PERCENT", base.drop_percent)?,
        rise_percent: number("MONTAE_SUSPECT_RISE_PERCENT", base.rise_percent)?,
        confirmations: number("MONTAE_SUSPECT_CONFIRMATIONS", base.confirmations)?,
        recheck_micros: number::<i64>(
            "MONTAE_SUSPECT_RECHECK_MINUTES",
            base.recheck_micros / 60_000_000,
        )?
        .saturating_mul(60_000_000),
    }
    .validated()
}

fn config() -> Result<WorkerConfig, String> {
    let worker_id =
        env("MONTAE_WORKER_ID").unwrap_or_else(|| format!("worker-{}", std::process::id()));
    let lease_seconds: u64 = number("MONTAE_WORKER_LEASE_SECONDS", 300)?;
    if !(30..=3_600).contains(&lease_seconds) {
        return Err(format!(
            "MONTAE_WORKER_LEASE_SECONDS deve ser de 30 a 3600: {lease_seconds}"
        ));
    }
    let mut config = WorkerConfig::new(worker_id);
    config.suspect = suspect_policy()?;
    config.lease = Duration::from_secs(lease_seconds);
    config.lease_renew_every = Duration::from_secs(lease_seconds / 3);
    Ok(config)
}

async fn pool() -> Result<montae_db::PgPool, String> {
    let url = env("DATABASE_URL").ok_or("defina DATABASE_URL com a conexão do PostgreSQL")?;
    let pool = lazy_pool(
        options_from_url(&url, "montae-worker")?,
        PoolLimits {
            max_connections: 3,
            ..PoolLimits::TOOL
        },
    );
    let schema = check_schema(&pool)
        .await
        .map_err(|error| format!("não foi possível ler o banco: {error}"))?;
    if !schema.is_usable() {
        return Err(format!(
            "o banco não tem as migrações deste binário ({schema:?}); rode montae-db migrate"
        ));
    }
    Ok(pool)
}

fn main() -> ExitCode {
    // Logs estruturados no stderr; o stdout fica para os relatórios dos comandos.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("não foi possível iniciar o runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    match runtime.block_on(run(&args)) {
        Ok(code) => code,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: &[String]) -> Result<ExitCode, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let registry = Registry::authorized();
    match args.as_slice() {
        ["adapters"] => {
            if registry.is_empty() {
                println!(
                    "Nenhum adaptador autorizado: nenhuma fonte oficial foi aprovada (docs/fontes/FONTES_E_AFILIADOS.md)."
                );
            } else {
                for key in registry.keys() {
                    println!("{key}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        ["assign", store, adapter] => {
            let adapter = (*adapter != "none").then_some(*adapter);
            if let Some(key) = adapter
                && registry.get(key).is_none()
            {
                return Err(format!(
                    "o adaptador {key} não está autorizado neste binário; veja `montae-worker adapters`"
                ));
            }
            let pool = pool().await?;
            if !assign_adapter(&pool, store, adapter)
                .await
                .map_err(|error| error.to_string())?
            {
                return Err(format!("loja desconhecida: {store}"));
            }
            println!(
                "{store}: coleta automática {}",
                adapter.map_or("desligada".to_owned(), |key| format!(
                    "pelo adaptador {key}"
                ))
            );
            Ok(ExitCode::SUCCESS)
        }
        ["status"] => {
            let pool = pool().await?;
            let report = queue_report(&pool)
                .await
                .map_err(|error| error.to_string())?;
            let max_lag: i64 = number("MONTAE_WORKER_MAX_LAG_MINUTES", 90)?;
            print!("{}", describe(&report));
            Ok(if healthy(&report, max_lag * 60_000_000) {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        ["run"] | ["serve"] => {
            let pool = pool().await?;
            let config = config()?;
            tracing::info!(
                worker = %config.worker_id,
                adapters = ?registry.keys(),
                suspect_drop_percent = config.suspect.drop_percent,
                suspect_rise_percent = config.suspect.rise_percent,
                suspect_confirmations = config.suspect.confirmations,
                "worker iniciado; limiar de preço suspeito provisório (C-05)"
            );
            let (stop, shutdown) = tokio::sync::watch::channel(false);
            tokio::spawn(async move {
                wait_for_signal().await;
                tracing::info!("parada pedida; encerrando a tentativa em andamento");
                let _ = stop.send(true);
            });
            let worker = Worker::new(pool, registry, config, shutdown);
            if args == ["serve"] {
                worker.serve().await.map_err(|error| error.to_string())?;
                return Ok(ExitCode::SUCCESS);
            }
            match worker
                .run_cycle()
                .await
                .map_err(|error| error.to_string())?
            {
                CycleOutcome::Busy => println!("Outro worker está coletando; nada feito."),
                CycleOutcome::Stopped { attempts } => {
                    println!("Parado depois de {} tentativa(s).", attempts.len());
                }
                CycleOutcome::Done {
                    attempts,
                    recovered,
                } => {
                    println!(
                        "Ciclo encerrado: {} tentativa(s), {recovered} recuperada(s).",
                        attempts.len()
                    );
                    for attempt in attempts {
                        println!(
                            "  {}: {} · verificadas {}, atualizadas {}, recusadas {}, reativadas {}",
                            attempt.store,
                            attempt.outcome.as_str(),
                            attempt.report.offers_verified,
                            attempt.report.offers_updated,
                            attempt.report.offers_rejected,
                            attempt.report.offers_reactivated
                        );
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(USAGE.to_owned()),
    }
}

async fn wait_for_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

/// Fila atrasada ou worker parado (PT-10). Sem loja com adaptador, não há o que atrasar.
fn healthy(report: &QueueReport, max_lag: i64) -> bool {
    let collecting = report.stores.iter().any(|store| store.adapter.is_some());
    if !collecting {
        return true;
    }
    let worker_alive = report
        .worker
        .as_ref()
        .is_some_and(|worker| report.now - worker.heartbeat_at <= max_lag);
    report.lag() <= max_lag && worker_alive
}

fn time(micros: Option<i64>) -> String {
    micros.map_or("—".to_owned(), format_utc_micros)
}

fn describe(report: &QueueReport) -> String {
    let mut out = String::new();
    let collecting: Vec<_> = report
        .stores
        .iter()
        .filter(|store| store.adapter.is_some())
        .collect();
    out.push_str(&format!("Agora: {}\n", format_utc_micros(report.now)));
    match &report.worker {
        None => out.push_str("Worker: nunca rodou\n"),
        Some(worker) => out.push_str(&format!(
            "Worker: {} ({}), último sinal {}, loja atual {}, último ciclo {} → {}, próximo {}\n",
            worker.worker_id,
            worker.state,
            format_utc_micros(worker.heartbeat_at),
            worker.current_store.as_deref().unwrap_or("—"),
            time(worker.last_cycle_started_at),
            time(worker.last_cycle_finished_at),
            time(worker.next_wakeup_at),
        )),
    }
    out.push_str(&format!(
        "Lojas com coleta automática: {} · suspensas: {} · atraso da fila: {} min\n",
        collecting.len(),
        collecting
            .iter()
            .filter(|store| store.status == montae_core::lifecycle::store::StoreStatus::Suspended)
            .count(),
        report.lag() / 60_000_000
    ));
    for store in &report.stores {
        out.push_str(&format!(
            "- {} [{}] {} · falhas seguidas {} · próxima {} · lease até {} · última {} ({}, {} ms) · \
             verificadas {} · atualizadas {} · recusadas {} · reativadas {}\n",
            store.name,
            store.adapter.as_deref().unwrap_or("sem coleta automática"),
            store.status.as_str(),
            store.consecutive_failures,
            time(store.next_attempt_at),
            time(store.lease_until),
            time(store.last_attempt_at),
            store.last_attempt_outcome.as_deref().unwrap_or("—"),
            store
                .last_attempt_duration_ms
                .map_or("—".to_owned(), |ms| ms.to_string()),
            store.last_offers_verified.map_or("—".to_owned(), |n| n.to_string()),
            store.last_offers_updated.map_or("—".to_owned(), |n| n.to_string()),
            store.last_offers_rejected.map_or("—".to_owned(), |n| n.to_string()),
            store.last_offers_reactivated.map_or("—".to_owned(), |n| n.to_string()),
        ));
    }
    out
}
