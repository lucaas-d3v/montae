use std::process::ExitCode;

use montador_backend::api::build_app_with_origins;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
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
        .map_err(|error| format!("CatalogLoadError: {error}"))?
        .with_price_windows(config.fresh_price_days, config.max_price_age_days)?;
    tracing::info!(
        path = %config.catalog_path.display(),
        state = catalog.state.as_str(),
        components = catalog.components.len(),
        prices = catalog.prices.len(),
        fresh_price_days = catalog.fresh_price_days,
        max_price_age_days = catalog.max_price_age_days,
        "catálogo carregado"
    );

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
        build_app_with_origins(catalog, config.cors_origins),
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
