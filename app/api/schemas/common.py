from __future__ import annotations

from typing import Literal

from pydantic import BaseModel


class ErrorResponse(BaseModel):
    error_code: str
    message: str
    details: str | None = None


class HealthResponse(BaseModel):
    status: Literal["ok"] = "ok"
