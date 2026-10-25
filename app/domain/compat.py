from __future__ import annotations

from dataclasses import dataclass

from app.domain.enums import CompatStatus


@dataclass(frozen=True, slots=True)
class CompatResult:
    status: CompatStatus
    reason: str | None = None
    code: str | None = None

    def __post_init__(self) -> None:
        object.__setattr__(self, "status", CompatStatus(self.status))
        if self.reason is not None and not isinstance(self.reason, str):
            raise TypeError("compatibility reason must be a string or None")
        if self.code is not None and not isinstance(self.code, str):
            raise TypeError("compatibility code must be a string or None")


@dataclass(frozen=True, slots=True)
class RuleCheck:
    """Machine-readable result of one compatibility rule."""

    rule: str
    status: CompatStatus
    reason: str | None = None
    code: str | None = None

    def __post_init__(self) -> None:
        if not isinstance(self.rule, str) or not self.rule.strip():
            raise ValueError("rule check name must be a non-empty string")
        object.__setattr__(self, "status", CompatStatus(self.status))
        if self.reason is not None and not isinstance(self.reason, str):
            raise TypeError("rule check reason must be a string or None")
        if self.code is not None and not isinstance(self.code, str):
            raise TypeError("rule check code must be a string or None")

    @classmethod
    def from_compat(cls, rule: str, result: CompatResult) -> RuleCheck:
        return cls(
            rule=rule,
            status=result.status,
            reason=result.reason,
            code=result.code,
        )
