//! CORS com a mesma política e os mesmos headers do `CORSMiddleware` do Starlette usado antes.
//!
//! O `CorsLayer` do tower-http tem outra semântica em preflights recusados (não responde 400) e no
//! `Vary`; como o contrato é observável pelo frontend, a política fica explícita aqui.
//!
//! As origens de desenvolvimento valem sempre. Em implantação, `MONTADOR_CORS_ORIGINS` acrescenta as
//! origens do frontend publicado.

use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

const ALLOWED_ORIGINS: [&str; 4] = [
    "http://localhost:5173",
    "http://127.0.0.1:5173",
    "http://localhost:4173",
    "http://127.0.0.1:4173",
];
const ALLOWED_METHODS: [&str; 8] = [
    "DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT", "QUERY",
];
const PREFLIGHT_VARY: &str = "Origin, Access-Control-Request-Method, Access-Control-Request-Headers, Access-Control-Request-Private-Network";
const PRIVATE_NETWORK: HeaderName =
    HeaderName::from_static("access-control-request-private-network");

/// Origens aceitas além das de desenvolvimento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedOrigins {
    extra: Arc<[String]>,
}

impl Default for AllowedOrigins {
    fn default() -> Self {
        Self {
            extra: Arc::from([]),
        }
    }
}

impl AllowedOrigins {
    /// Lê uma lista separada por vírgulas, como `https://a.test,https://b.test`. Curinga é recusado:
    /// as respostas permitem credenciais, e a origem precisa ser exata.
    pub fn parse(list: &str) -> Result<Self, String> {
        let extra = list
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(normalize_origin)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            extra: extra.into(),
        })
    }

    pub fn configured(&self) -> &[String] {
        &self.extra
    }

    fn allows(&self, origin: &HeaderValue) -> bool {
        ALLOWED_ORIGINS
            .iter()
            .copied()
            .chain(self.extra.iter().map(String::as_str))
            .any(|allowed| allowed.as_bytes() == origin.as_bytes())
    }
}

/// Uma origem é esquema e host, com porta opcional. Navegadores a enviam em minúsculas e sem barra.
fn normalize_origin(raw: &str) -> Result<String, String> {
    let origin = raw.strip_suffix('/').unwrap_or(raw).to_ascii_lowercase();
    let authority = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"));
    let valid = authority.is_some_and(|authority| {
        let (host, port) = authority.split_once(':').unwrap_or((authority, "0"));
        !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
            && port.parse::<u16>().is_ok()
    });
    if valid {
        Ok(origin)
    } else {
        Err(format!(
            "MONTADOR_CORS_ORIGINS tem uma origem inválida: {raw:?}; \
             informe esquema e host exatos, sem curinga nem caminho"
        ))
    }
}

fn preflight(request: &Request<Body>, origin: &HeaderValue, allowed: &AllowedOrigins) -> Response {
    let headers = request.headers();
    let mut failures = Vec::new();
    let origin_allowed = allowed.allows(origin);
    if !origin_allowed {
        failures.push("origin");
    }
    let method_allowed = headers
        .get(header::ACCESS_CONTROL_REQUEST_METHOD)
        .is_some_and(|method| {
            ALLOWED_METHODS
                .iter()
                .any(|allowed| allowed.as_bytes() == method.as_bytes())
        });
    if !method_allowed {
        failures.push("method");
    }
    if headers.contains_key(&PRIVATE_NETWORK) {
        failures.push("private-network");
    }

    let (status, text) = if failures.is_empty() {
        (StatusCode::OK, "OK".to_owned())
    } else {
        (
            StatusCode::BAD_REQUEST,
            format!("Disallowed CORS {}", failures.join(", ")),
        )
    };
    let requested_headers = headers.get(header::ACCESS_CONTROL_REQUEST_HEADERS).cloned();

    let mut response = (status, text).into_response();
    let out = response.headers_mut();
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    out.insert(header::VARY, HeaderValue::from_static(PREFLIGHT_VARY));
    out.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("DELETE, GET, HEAD, OPTIONS, PATCH, POST, PUT, QUERY"),
    );
    out.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static("600"),
    );
    out.insert(
        header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static("true"),
    );
    if origin_allowed {
        out.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
    }
    if let Some(requested_headers) = requested_headers {
        out.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, requested_headers);
    }
    response
}

pub async fn cors(
    State(allowed): State<AllowedOrigins>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let origin = request.headers().get(header::ORIGIN).cloned();
    if let Some(origin) = &origin
        && request.method() == Method::OPTIONS
        && request
            .headers()
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD)
    {
        return preflight(&request, origin, &allowed);
    }

    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if let Some(origin) = origin {
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
            HeaderValue::from_static("true"),
        );
        if allowed.allows(&origin) {
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        }
    }
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    response
}
