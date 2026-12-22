//! Montagem da aplicação e roteamento.
//!
//! O roteamento é uma tabela explícita em vez de `axum::Router::route` porque a semântica observável
//! é a do Starlette: path percent-decoded, `HEAD` só nas rotas de documentação, 405 com `Allow`
//! específico da rota e redirecionamento 307 de barra final. O `Router` entra para os middlewares.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use super::bench::{check, options};
use super::cors::{AllowedOrigins, cors};
use super::dto::{CatalogResponse, HealthResponse, PriceHealthOut};
use super::errors::{ApiError, json_response};
use super::limits::SearchLimiter;
use super::offer::{OFFER_PREFIX, offer_redirect};
use super::recommend::recommend_at;
use super::validation::validate_recommend;
use crate::catalog::{Catalog, PriceState};
use crate::clock::Clock;
use crate::domain::enums::CatalogState;
use crate::py::text::percent_decode;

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
    pub catalog: Arc<Catalog>,
    pub search_limiter: SearchLimiter,
    /// Relógio que julga a validade dos preços; o do sistema, fora dos testes E2E.
    pub clock: Clock,
}

#[derive(Clone, Copy)]
enum Route<'a> {
    Health,
    Catalog,
    Recommend,
    Check,
    Options,
    Compare,
    Offer(&'a str),
    OpenApi,
    Docs,
    Redoc,
    OAuth2Redirect,
}

impl<'a> Route<'a> {
    fn resolve(path: &'a str) -> Option<Self> {
        if let Some(price_id) = path.strip_prefix(OFFER_PREFIX) {
            return (!price_id.is_empty() && !price_id.contains('/'))
                .then_some(Self::Offer(price_id));
        }
        Some(match path {
            "/health" => Self::Health,
            "/api/v1/catalog/components" => Self::Catalog,
            "/api/v1/mount/recommend" => Self::Recommend,
            "/api/v1/mount/check" => Self::Check,
            "/api/v1/mount/options" => Self::Options,
            "/api/v1/mount/compare" => Self::Compare,
            "/openapi.json" => Self::OpenApi,
            "/docs" => Self::Docs,
            "/redoc" => Self::Redoc,
            "/docs/oauth2-redirect" => Self::OAuth2Redirect,
            _ => return None,
        })
    }

    fn allows(self, method: &Method) -> bool {
        match self {
            Self::Health | Self::Catalog | Self::Offer(_) => method == Method::GET,
            Self::Recommend | Self::Check | Self::Options | Self::Compare => method == Method::POST,
            Self::OpenApi | Self::Docs | Self::Redoc | Self::OAuth2Redirect => {
                method == Method::GET || method == Method::HEAD
            }
        }
    }

    const fn allow_header(self) -> &'static str {
        match self {
            Self::Health | Self::Catalog | Self::Offer(_) => "GET",
            Self::Recommend | Self::Check | Self::Options | Self::Compare => "POST",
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
    let state = AppState {
        catalog: Arc::new(catalog),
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
pub(super) fn quote_url(url: &str) -> String {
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
        Route::Health => health(&state.catalog, state.clock.now_utc_micros()),
        Route::Catalog => json(&CatalogResponse::at(
            state.catalog.as_ref(),
            state.clock.now_utc_micros(),
        )),
        Route::Recommend => recommend_handler(state, request)
            .await
            .unwrap_or_else(IntoResponse::into_response),
        Route::Check => check_handler(&state.catalog, request)
            .await
            .unwrap_or_else(IntoResponse::into_response),
        Route::Options => options_handler(&state.catalog, request)
            .await
            .unwrap_or_else(IntoResponse::into_response),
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
        Route::Offer(price_id) => {
            offer_redirect(&state.catalog, price_id, state.clock.now_utc_micros())
        }
        Route::OpenApi => asset(OPENAPI_JSON, "application/json"),
        Route::Docs => asset(DOCS_HTML, "text/html; charset=utf-8"),
        Route::Redoc => asset(REDOC_HTML, "text/html; charset=utf-8"),
        Route::OAuth2Redirect => asset(OAUTH2_REDIRECT_HTML, "text/html; charset=utf-8"),
    }
}

/// Sem catálogo não há produto: 503, para a plataforma não tratar o serviço como saudável. Com preços
/// vencidos, o catálogo continua navegável, e reiniciar não ajuda: 200 com `degraded`, para quem
/// monitora agir.
fn health(catalog: &Catalog, now_utc_micros: i64) -> Response {
    let report = catalog.price_report(now_utc_micros);
    let (code, status) = if catalog.state != CatalogState::Loaded {
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
    } else if matches!(report.state(), PriceState::Stale | PriceState::NoPrices) {
        (StatusCode::OK, "degraded")
    } else {
        (StatusCode::OK, "ok")
    };
    let body = serde_json::to_vec(&HealthResponse {
        status,
        catalog_state: catalog.state,
        prices: PriceHealthOut::new(
            &report,
            catalog.fresh_price_days,
            catalog.max_price_age_days,
        ),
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

async fn read_body(body: Body) -> Result<Bytes, ApiError> {
    tokio::time::timeout(BODY_READ_TIMEOUT, to_bytes(body, MAX_BODY_BYTES))
        .await
        .map_err(|_| ApiError::request_timeout())?
        .map_err(|_| ApiError::payload_too_large())
}

/// Avalia no máximo oito peças: é barato, então não passa pelo limite de buscas simultâneas.
async fn check_handler(catalog: &Catalog, request: Request<Body>) -> Result<Response, ApiError> {
    let (parts, body) = request.into_parts();
    let body = read_body(body).await?;
    check(catalog, &parts.headers, &body).map(|body| json_response(StatusCode::OK, body))
}

/// Uma avaliação por peça da categoria: dezenas, não dezenas de milhares.
async fn options_handler(catalog: &Catalog, request: Request<Body>) -> Result<Response, ApiError> {
    let (parts, body) = request.into_parts();
    let body = read_body(body).await?;
    options(catalog, &parts.headers, &body).map(|body| json_response(StatusCode::OK, body))
}

async fn recommend_handler(state: AppState, request: Request<Body>) -> Result<Response, ApiError> {
    let (parts, body) = request.into_parts();
    let body = read_body(body).await?;

    let query = parts.uri.query().unwrap_or_default();
    let (mount_request, pagination) = validate_recommend(query, &parts.headers, &body)?;
    // Quem espera na fila não precisa manter o corpo, que pode ter até 1 MiB.
    drop(body);

    let permit = state
        .search_limiter
        .acquire()
        .await
        .ok_or_else(ApiError::service_busy)?;
    // A vaga acompanha a thread: se o cliente desistir, a busca continua e segue contando no limite.
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let now = state.clock.now_utc_micros();
        recommend_at(&state.catalog, &mount_request, &pagination, now)
    })
    .await;
    match task {
        Ok(result) => result.map(|body| json_response(StatusCode::OK, body)),
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    }
}
