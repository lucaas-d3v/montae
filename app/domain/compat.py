from __future__ import annotations

from dataclasses import dataclass

from app.domain.enums import CompatStatus


@dataclass(frozen=True, slots=True)
class CompatResult:
    status: CompatStatus
    reason: str | None = None

    def __post_init__(self) -> None:
        object.__setattr__(self, "status", CompatStatus(self.status))
        if self.reason is not None and not isinstance(self.reason, str):
            raise TypeError("compatibility reason must be a string or None")
