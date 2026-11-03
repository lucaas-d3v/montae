use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// Erro no formato `{error_code, message, details}` do contrato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub status: StatusCode,
    pub error_code: &'static str,
    pub message: &'static str,
    pub details: Option<String>,
    pub allow: Option<&'static str>,
    pub retry_after: Option<&'static str>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error_code: &'a str,
    message: &'a str,
    details: Option<&'a str>,
}

impl ApiError {
    pub const fn new(
        status: StatusCode,
        error_code: &'static str,
        message: &'static str,
        details: Option<String>,
    ) -> Self {
        Self {
            status,
            error_code,
            message,
            details,
            allow: None,
            retry_after: None,
        }
    }

    pub const fn not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            "Rota não encontrada.",
            None,
        )
    }

    /// Componente que o catálogo nunca teve. O código é o mesmo de rota inexistente.
    pub const fn component_not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            "Componente não encontrado.",
            None,
        )
    }

    pub fn method_not_allowed(allow: &'static str) -> Self {
        Self {
            allow: Some(allow),
            ..Self::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "METHOD_NOT_ALLOWED",
                "Método não suportado.",
                None,
            )
        }
    }

    pub fn body_parse_failed() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "BAD_REQUEST",
            "Requisição inválida.",
            Some("There was an error parsing the body".to_owned()),
        )
    }

    pub const fn validation(details: String) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "VALIDATION_ERROR",
            "Requisição inválida.",
            Some(details),
        )
    }

    pub fn payload_too_large() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PAYLOAD_TOO_LARGE",
            "Requisição muito grande.",
            Some("Request body exceeds the maximum allowed size".to_owned()),
        )
    }

    /// Todas as vagas de busca seguem ocupadas. O corpo não traz detalhes internos de capacidade.
    pub fn service_busy() -> Self {
        Self {
            retry_after: Some("5"),
            ..Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "SERVICE_BUSY",
                "O motor está ocupado agora. Tente novamente em alguns segundos.",
                None,
            )
        }
    }

    pub fn request_timeout() -> Self {
        Self::new(
            StatusCode::REQUEST_TIMEOUT,
            "HTTP_408",
            "Request Timeout",
            Some("Request Timeout".to_owned()),
        )
    }
}

/// Resposta JSON com o `content-type` exato usado pelo contrato.
pub fn json_response(status: StatusCode, body: Vec<u8>) -> Response {
    let mut response = (status, body).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = serde_json::to_vec(&ErrorBody {
            error_code: self.error_code,
            message: self.message,
            details: self.details.as_deref(),
        })
        .expect("o corpo de erro é sempre serializável");
        let mut response = json_response(self.status, body);
        if let Some(allow) = self.allow {
            response
                .headers_mut()
                .insert(header::ALLOW, HeaderValue::from_static(allow));
        }
        if let Some(seconds) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static(seconds));
        }
        response
    }
}
