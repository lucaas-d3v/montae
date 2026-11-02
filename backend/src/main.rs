use std::process::ExitCode;

use montador_backend::api::build_app_with_limiter;
use montador_backend::api::limits::SearchLimiter;
use montador_backend::catalog::PriceState;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::check_prices;
use montador_backend::config::Config;
use montador_backend::py::datetime::now_utc_micros;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("check-prices") {
        return check_prices::run(&args[1..]);
    }
    serve()
}

#[tokio::main]
async fn serve() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env()?;
    // Um catálogo inválido impede o startup: dados corrompidos nunca viram catálogo vazio.
    let catalog = load_catalog_or_unavailable(&config.catalog_path)
        .map_err(|error| format!("CatalogLoadError: {error}"))?;
    tracing::info!(
        path = %config.catalog_path.display(),
        state = catalog.state.as_str(),
        components = catalog.components.len(),
        prices = catalog.prices.len(),
        "catálogo carregado"
    );
    let prices = catalog.price_report(now_utc_micros());
    if prices.state() != PriceState::Current {
        tracing::warn!(
            state = ?prices.state(),
            stale = prices.stale,
            expiring_soon = prices.expiring_soon,
            oldest = prices.oldest_observed_at,
            "preços exigem atualização; veja docs/process/ATUALIZACAO_PRECOS.md"
        );
    }

    tracing::info!(
        origins = ?config.cors_origins.configured(),
        "origens CORS adicionais"
    );

    let listener = tokio::net::TcpListener::bind((config.host.as_str(), config.port))
        .await
        .map_err(|error| {
            format!(
                "não foi possível abrir {}:{}: {error}",
                config.host, config.port
            )
        })?;
    tracing::info!("servindo em http://{}:{}", config.host, config.port);

    axum::serve(
        listener,
        build_app_with_limiter(
            catalog,
            config.cors_origins,
            SearchLimiter::with_capacity(config.max_concurrent_searches),
        ),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .map_err(|error| format!("erro no servidor HTTP: {error}"))
}

async fn shutdown_signal() {
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!("falha ao aguardar SIGINT: {error}");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!("falha ao aguardar SIGTERM: {error}");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
    tracing::info!("encerrando");
}
