from __future__ import annotations

from dataclasses import dataclass

from app.domain.component import Component
from app.domain.enums import CompatStatus, Currency, FinancialStatus
from app.domain.price import Money


@dataclass(frozen=True, slots=True)
class BuildConfig:
    id: str
    cpu: Component
    motherboard: Component
    ram: tuple[Component, ...]
    storage: tuple[Component, ...]
    gpu: Component | None
    psu: Component
    cooler: Component | None
    case: Component | None
    compatibility: CompatStatus
    compatibility_notes: tuple[str, ...]
    total: Money | None
    currency: Currency
    financial_status: FinancialStatus

    def __post_init__(self) -> None:
        if not isinstance(self.id, str) or not self.id:
            raise ValueError("build id must be a non-empty string")
        object.__setattr__(self, "compatibility", CompatStatus(self.compatibility))
        object.__setattr__(self, "financial_status", FinancialStatus(self.financial_status))
        object.__setattr__(self, "currency", Currency(self.currency))

        if self.compatibility == CompatStatus.INCOMPATIBLE:
            raise ValueError("an incompatible build must not be emitted as a configuration")
        if not isinstance(self.ram, tuple):
            object.__setattr__(self, "ram", tuple(self.ram))
        if not isinstance(self.storage, tuple):
            object.__setattr__(self, "storage", tuple(self.storage))
        if not isinstance(self.compatibility_notes, tuple):
            object.__setattr__(self, "compatibility_notes", tuple(self.compatibility_notes))

        if self.total is None:
            if self.financial_status != FinancialStatus.INDETERMINATE:
                raise ValueError("a build without a total price must be financially indeterminate")
        else:
            if not isinstance(self.total, Money):
                raise TypeError("build total must be Money or None")
            if self.total.currency != self.currency:
                raise ValueError("build total currency must match the build currency")
            if self.financial_status == FinancialStatus.INDETERMINATE:
                raise ValueError("a build with a known total cannot be financially indeterminate")


@dataclass(frozen=True, slots=True)
class Rejection:
    reason: str
    detail: str | None = None

    def __post_init__(self) -> None:
        if not isinstance(self.reason, str) or not self.reason:
            raise ValueError("rejection reason must be a non-empty string")
        if self.detail is not None and not isinstance(self.detail, str):
            raise TypeError("rejection detail must be a string or None")


@dataclass(frozen=True, slots=True)
class GenerationResult:
    configs: tuple[BuildConfig, ...] = ()
    rejected: tuple[Rejection, ...] = ()
    limit_reached: bool = False

    def __post_init__(self) -> None:
        if not isinstance(self.configs, tuple):
            object.__setattr__(self, "configs", tuple(self.configs))
        if not isinstance(self.rejected, tuple):
            object.__setattr__(self, "rejected", tuple(self.rejected))
