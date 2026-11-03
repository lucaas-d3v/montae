//! Montagem da aplicação e roteamento.
//!
//! O roteamento é uma tabela explícita em vez de `axum::Router::route` porque a semântica observável
//! é a do Starlette: path percent-decoded, `HEAD` só nas rotas de documentação, 405 com `Allow`
//! específico da rota e redirecionamento 307 de barra final. O `Router` entra para os middlewares.

use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use super::cors::{AllowedOrigins, cors};
use super::dto::{CatalogResponse, DatabaseHealthOut, HealthResponse, PriceHealthOut};
use super::errors::{ApiError, json_response};
use super::history::{component_in_path, price_history};
use super::limits::SearchLimiter;
use super::recommend::recommend_versioned;
use super::validation::validate_recommend;
use crate::catalog::{Catalog, PriceState};
use crate::clock::Clock;
use crate::domain::enums::CatalogState;
use crate::domain::price::format_utc_micros;
use crate::py::text::percent_decode;
use crate::source::{CatalogSource, DatabaseState};

/// Limite do corpo de requisição. Um pedido válido tem poucas dezenas de bytes.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;
/// Prazo para receber o corpo de requisição.
pub const BODY_READ_TIMEOUT: Duration = Duration::from_secs(30);

const OPENAPI_JSON: &[u8] = include_bytes!("../../assets/openapi.json");
const DOCS_HTML: &[u8] = include_bytes!("../../assets/docs.html");
const REDOC_HTML: &[u8] = include_bytes!("../../assets/redoc.html");
const OAUTH2_REDIRECT_HTML: &[u8] = include_bytes!("../../assets/oauth2-redirect.html");

#[derive(Clone)]
pub struct AppState {
    /// Arquivo ou banco; cada requisição usa um único instantâneo dele.
    pub source: CatalogSource,
    pub search_limiter: SearchLimiter,
    /// Relógio que julga a validade dos preços; o do sistema, fora dos testes E2E.
    pub clock: Clock,
}

#[derive(Clone, Copy)]
enum Route {
    Health,
    Catalog,
    Recommend,
    Compare,
    PriceHistory,
    OpenApi,
    Docs,
    Redoc,
    OAuth2Redirect,
}

impl Route {
    fn resolve(path: &str) -> Option<Self> {
        Some(match path {
            "/health" => Self::Health,
            "/api/v1/catalog/components" => Self::Catalog,
            "/api/v1/mount/recommend" => Self::Recommend,
            "/api/v1/mount/compare" => Self::Compare,
            "/openapi.json" => Self::OpenApi,
            "/docs" => Self::Docs,
            "/redoc" => Self::Redoc,
            "/docs/oauth2-redirect" => Self::OAuth2Redirect,
            _ if component_in_path(path).is_some() => Self::PriceHistory,
            _ => return None,
        })
    }

    fn allows(self, method: &Method) -> bool {
        match self {
            Self::Health | Self::Catalog | Self::PriceHistory => method == Method::GET,
            Self::Recommend | Self::Compare => method == Method::POST,
            Self::OpenApi | Self::Docs | Self::Redoc | Self::OAuth2Redirect => {
                method == Method::GET || method == Method::HEAD
            }
        }
    }

    const fn allow_header(self) -> &'static str {
        match self {
            Self::Health | Self::Catalog | Self::PriceHistory => "GET",
            Self::Recommend | Self::Compare => "POST",
            Self::OpenApi | Self::Docs | Self::Redoc | Self::OAuth2Redirect => "GET, HEAD",
        }
    }
}

/// Constrói a aplicação só com as origens CORS de desenvolvimento.
pub fn build_app(catalog: Catalog) -> Router {
    build_app_with_origins(catalog, AllowedOrigins::default())
}

/// Constrói a aplicação. A captura de panic fica fora do CORS, como o `ServerErrorMiddleware`.
pub fn build_app_with_origins(catalog: Catalog, origins: AllowedOrigins) -> Router {
    build_app_with_limiter(catalog, origins, SearchLimiter::default())
}

/// Constrói a aplicação com um limite próprio de buscas simultâneas.
pub fn build_app_with_limiter(
    catalog: Catalog,
    origins: AllowedOrigins,
    search_limiter: SearchLimiter,
) -> Router {
    build_app_with_clock(catalog, origins, search_limiter, Clock::System)
}

/// Constrói a aplicação com um relógio próprio para julgar a validade dos preços.
pub fn build_app_with_clock(
    catalog: Catalog,
    origins: AllowedOrigins,
    search_limiter: SearchLimiter,
    clock: Clock,
) -> Router {
    build_app_with_source(CatalogSource::file(catalog), origins, search_limiter, clock)
}

/// Constrói a aplicação sobre uma fonte de catálogo: arquivo ou banco.
pub fn build_app_with_source(
    source: CatalogSource,
    origins: AllowedOrigins,
    search_limiter: SearchLimiter,
    clock: Clock,
) -> Router {
    let state = AppState {
        source,
        search_limiter,
        clock,
    };
    apply_layers_with_origins(Router::new().fallback(dispatch).with_state(state), origins)
}

/// Middlewares comuns a toda resposta, com as origens de desenvolvimento.
pub fn apply_layers(router: Router) -> Router {
    apply_layers_with_origins(router, AllowedOrigins::default())
}

/// Middlewares comuns a toda resposta.
pub fn apply_layers_with_origins(router: Router, origins: AllowedOrigins) -> Router {
    router
        .layer(middleware::from_fn_with_state(origins, cors))
        .layer(CatchPanicLayer::custom(|_| internal_server_error()))
        .layer(
            // Log de acesso: método, URI, status e latência. Corpo e headers nunca são registrados.
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
}

fn internal_server_error() -> Response {
    let mut response = (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

/// `quote(url, safe=":/%#?=@[]!$&'()*+,;")` do `RedirectResponse`.
fn quote_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for byte in url.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.-~:/%#?=@[]!$&'()*+,;".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn redirect(request: &Request<Body>, target: &str) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
    let mut location = host.map_or_else(
        || target.to_owned(),
        |host| format!("http://{host}{target}"),
    );
    if let Some(query) = request.uri().query() {
        location.push('?');
        location.push_str(query);
    }
    let mut response = StatusCode::TEMPORARY_REDIRECT.into_response();
    if let Ok(value) = HeaderValue::from_str(&quote_url(&location)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

async fn dispatch(State(state): State<AppState>, request: Request<Body>) -> Response {
    let path = percent_decode(request.uri().path());
    let Some(route) = Route::resolve(&path) else {
        if path != "/" {
            let alternative = path.trim_end_matches('/');
            if path.ends_with('/') && Route::resolve(alternative).is_some() {
                return redirect(&request, alternative);
            }
        }
        return ApiError::not_found().into_response();
    };
    if !route.allows(request.method()) {
        return ApiError::method_not_allowed(route.allow_header()).into_response();
    }
    match route {
        Route::Health => health(&state, state.clock.now_utc_micros()),
        Route::Catalog => {
            state.source.mark_traffic();
            let snapshot = state.source.snapshot();
            json(&CatalogResponse::versioned(
                &snapshot.catalog,
                snapshot.version,
            ))
        }
        Route::Recommend => recommend_handler(state, request)
            .await
            .unwrap_or_else(IntoResponse::into_response),
        Route::PriceHistory => {
            let component = component_in_path(&path).expect("rota resolvida pelo caminho");
            price_history(
                &state.source,
                component,
                request.uri().query().unwrap_or_default(),
                state.clock.now_utc_micros(),
            )
            .await
            .unwrap_or_else(IntoResponse::into_response)
        }
        Route::Compare => ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "NOT_IMPLEMENTED",
            "Endpoint não implementado nesta etapa.",
            Some(
                "A comparação exige configurações armazenadas; não há persistência nesta etapa."
                    .to_owned(),
            ),
        )
        .into_response(),
        Route::OpenApi => asset(OPENAPI_JSON, "application/json"),
        Route::Docs => asset(DOCS_HTML, "text/html; charset=utf-8"),
        Route::Redoc => asset(REDOC_HTML, "text/html; charset=utf-8"),
        Route::OAuth2Redirect => asset(OAUTH2_REDIRECT_HTML, "text/html; charset=utf-8"),
    }
}

/// Sem catálogo não há produto: 503, para a plataforma não tratar o serviço como saudável. Com preços
/// vencidos, o catálogo continua navegável, e reiniciar não ajuda: 200 com `degraded`, para quem
/// monitora agir. Com o banco, a última verificação falha também é `degraded`: o catálogo em memória
/// continua no ar, mas mudanças novas não chegam.
///
/// Só lê o que está em memória: nunca consulta o banco, para o health check da plataforma não manter
/// o banco acordado.
fn health(state: &AppState, now_utc_micros: i64) -> Response {
    let snapshot = state.source.snapshot();
    let catalog: &Catalog = &snapshot.catalog;
    let report = catalog.price_report(now_utc_micros);
    let database = state.source.database().map(|database| database.status());
    let database_failing = database.is_some_and(|status| status.state != DatabaseState::Ready);
    let (code, status) = if catalog.state != CatalogState::Loaded {
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
    } else if matches!(report.state(), PriceState::Stale | PriceState::NoPrices) || database_failing
    {
        (StatusCode::OK, "degraded")
    } else {
        (StatusCode::OK, "ok")
    };
    let body = serde_json::to_vec(&HealthResponse {
        status,
        catalog_state: catalog.state,
        prices: PriceHealthOut::new(&report, catalog.max_price_age_days),
        source: state.source.kind(),
        catalog_version: snapshot.version,
        database: database.map(|status| DatabaseHealthOut {
            state: status.state.as_str(),
            last_refresh_at: status.last_refresh_at.map(format_utc_micros),
            refresh_seconds: status.refresh_every.as_secs(),
        }),
    })
    .expect("as respostas são sempre serializáveis");
    json_response(code, body)
}

fn json<T: serde::Serialize>(value: &T) -> Response {
    let body = serde_json::to_vec(value).expect("as respostas são sempre serializáveis");
    json_response(StatusCode::OK, body)
}

fn asset(content: &'static [u8], content_type: &'static str) -> Response {
    let mut response = content.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}

async fn recommend_handler(state: AppState, request: Request<Body>) -> Result<Response, ApiError> {
    let (parts, body) = request.into_parts();
    let body = tokio::time::timeout(BODY_READ_TIMEOUT, to_bytes(body, MAX_BODY_BYTES))
        .await
        .map_err(|_| ApiError::request_timeout())?
        .map_err(|_| ApiError::payload_too_large())?;

    let query = parts.uri.query().unwrap_or_default();
    let (mount_request, pagination) = validate_recommend(query, &parts.headers, &body)?;
    // Quem espera na fila não precisa manter o corpo, que pode ter até 1 MiB.
    drop(body);

    state.source.mark_traffic();
    let permit = state
        .search_limiter
        .acquire()
        .await
        .ok_or_else(ApiError::service_busy)?;
    // Um único instantâneo do começo ao fim: a busca nunca mistura dois estados do catálogo.
    let snapshot = state.source.snapshot();
    // A vaga acompanha a thread: se o cliente desistir, a busca continua e segue contando no limite.
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let now = state.clock.now_utc_micros();
        recommend_versioned(
            &snapshot.catalog,
            snapshot.version,
            &mount_request,
            &pagination,
            now,
        )
    })
    .await;
    match task {
        Ok(result) => result.map(|body| json_response(StatusCode::OK, body)),
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    }
}
