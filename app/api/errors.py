from __future__ import annotations


class AppError(Exception):
    """Domain/HTTP error rendered with the project's ErrorResponse shape."""

    def __init__(
        self,
        status_code: int,
        error_code: str,
        message: str,
        details: str | None = None,
        headers: dict[str, str] | None = None,
    ) -> None:
        super().__init__(message)
        self.status_code = status_code
        self.error_code = error_code
        self.message = message
        self.details = details
        self.headers = headers
