from __future__ import annotations

import json

from fastapi import FastAPI, Request
from fastapi.exceptions import RequestValidationError
from fastapi.responses import JSONResponse
from starlette.exceptions import HTTPException as StarletteHTTPException

from app.api.errors import AppError
from app.api.schemas.common import ErrorResponse

_HTTP_ERRORS: dict[int, tuple[str, str]] = {
    400: ("BAD_REQUEST", "Requisição inválida."),
    401: ("UNAUTHORIZED", "Não autenticado."),
    403: ("FORBIDDEN", "Acesso negado."),
    404: ("NOT_FOUND", "Rota não encontrada."),
    405: ("METHOD_NOT_ALLOWED", "Método não suportado."),
    409: ("CONFLICT", "Conflito na requisição."),
    413: ("PAYLOAD_TOO_LARGE", "Requisição muito grande."),
    422: ("UNPROCESSABLE_ENTITY", "Não foi possível processar a requisição."),
    501: ("NOT_IMPLEMENTED", "Endpoint não implementado nesta etapa."),
}


def _error_response(
    status_code: int,
    error_code: str,
    message: str,
    details: str | None = None,
    headers: dict[str, str] | None = None,
) -> JSONResponse:
    body = ErrorResponse(error_code=error_code, message=message, details=details)
    return JSONResponse(
        status_code=status_code, content=body.model_dump(mode="json"), headers=headers
    )


def register_exception_handlers(application: FastAPI) -> None:
    @application.exception_handler(AppError)
    async def handle_app_error(_: Request, exc: AppError) -> JSONResponse:
        return _error_response(
            exc.status_code,
            exc.error_code,
            exc.message,
            exc.details,
            exc.headers,
        )

    @application.exception_handler(RequestValidationError)
    async def handle_validation_error(_: Request, exc: RequestValidationError) -> JSONResponse:
        details = json.dumps(exc.errors(), ensure_ascii=False, default=str)
        return _error_response(422, "VALIDATION_ERROR", "Requisição inválida.", details)

    @application.exception_handler(StarletteHTTPException)
    async def handle_http_exception(_: Request, exc: StarletteHTTPException) -> JSONResponse:
        error_code, message = _HTTP_ERRORS.get(
            exc.status_code,
            (f"HTTP_{exc.status_code}", str(exc.detail)),
        )
        details = None
        if exc.status_code not in {404, 405} and exc.detail is not None:
            details = str(exc.detail)
        return _error_response(
            exc.status_code,
            error_code,
            message,
            details,
            exc.headers,
        )
