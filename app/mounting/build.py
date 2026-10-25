from __future__ import annotations

from dataclasses import dataclass

from app.domain.compat import RuleCheck
from app.domain.component import Component
from app.domain.enums import CompatStatus, Currency, FinancialStatus
from app.domain.price import Money


def _unique_non_empty_ids(values: tuple[str, ...], field_name: str) -> tuple[str, ...]:
    seen: set[str] = set()
    result: list[str] = []
    for value in values:
        if not isinstance(value, str) or not value.strip():
            raise ValueError(f"{field_name} must contain non-empty component ids")
        if value in seen:
            continue
        seen.add(value)
        result.append(value)
    return tuple(result)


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
    checks: tuple[RuleCheck, ...] = ()
    known_subtotal: Money | None = None
    missing_price_component_ids: tuple[str, ...] = ()
    stale_price_component_ids: tuple[str, ...] = ()
    power_missing_component_ids: tuple[str, ...] = ()

    def __post_init__(self) -> None:
        if not isinstance(self.id, str) or not self.id:
            raise ValueError("build id must be a non-empty string")
        object.__setattr__(self, "compatibility", CompatStatus(self.compatibility))
        object.__setattr__(self, "financial_status", FinancialStatus(self.financial_status))
        object.__setattr__(self, "currency", Currency(self.currency))

        if self.compatibility == CompatStatus.INCOMPATIBLE:
            raise ValueError("an incompatible build must not be emitted as a configuration")
        for field_name in ("ram", "storage", "compatibility_notes", "checks"):
            value = getattr(self, field_name)
            if not isinstance(value, tuple):
                object.__setattr__(self, field_name, tuple(value))

        for check in self.checks:
            if not isinstance(check, RuleCheck):
                raise TypeError("build checks must be RuleCheck instances")
        for note in self.compatibility_notes:
            if not isinstance(note, str):
                raise TypeError("build compatibility notes must be strings")

        object.__setattr__(
            self,
            "missing_price_component_ids",
            _unique_non_empty_ids(
                tuple(self.missing_price_component_ids), "missing_price_component_ids"
            ),
        )
        object.__setattr__(
            self,
            "stale_price_component_ids",
            _unique_non_empty_ids(
                tuple(self.stale_price_component_ids), "stale_price_component_ids"
            ),
        )
        object.__setattr__(
            self,
            "power_missing_component_ids",
            _unique_non_empty_ids(
                tuple(self.power_missing_component_ids), "power_missing_component_ids"
            ),
        )

        if self.total is None:
            if self.financial_status != FinancialStatus.INDETERMINATE:
                raise ValueError("a build without a total price must be financially indeterminate")
            if self.known_subtotal is None:
                object.__setattr__(self, "known_subtotal", Money(0, self.currency))
        else:
            if not isinstance(self.total, Money):
                raise TypeError("build total must be Money or None")
            if self.total.currency != self.currency:
                raise ValueError("build total currency must match the build currency")
            if self.financial_status == FinancialStatus.INDETERMINATE:
                raise ValueError("a build with a known total cannot be financially indeterminate")
            if self.missing_price_component_ids:
                raise ValueError("a build with a known total cannot have missing prices")
            if self.known_subtotal is None:
                object.__setattr__(self, "known_subtotal", self.total)

        if not isinstance(self.known_subtotal, Money):
            raise TypeError("build known_subtotal must be Money")
        if self.known_subtotal.currency != self.currency:
            raise ValueError("build known subtotal currency must match the build currency")
        if self.total is not None and self.known_subtotal.amount_cents != self.total.amount_cents:
            raise ValueError("build known subtotal must equal the total when total is known")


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
