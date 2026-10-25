from __future__ import annotations

from dataclasses import dataclass

from app.domain.compat import RuleCheck
from app.domain.component import Component
from app.domain.enums import (
    CompatStatus,
    Currency,
    FinancialStatus,
    PsuAdequacy,
    RecommendationStatus,
)
from app.domain.power import PowerAssessment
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


def _unique_components(values: tuple[Component, ...]) -> tuple[Component, ...]:
    seen: set[str] = set()
    result: list[Component] = []
    for component in values:
        if not isinstance(component, Component):
            raise TypeError("selected components must be Component instances")
        if component.id in seen:
            continue
        seen.add(component.id)
        result.append(component)
    return tuple(result)


@dataclass(frozen=True, slots=True)
class BuildConfig:
    """A generated build with independent compatibility, power and financial states.

    ``compatibility`` covers component compatibility only (CPU/motherboard and
    RAM). PSU adequacy lives in ``psu_assessment`` and is never folded back into
    component compatibility. ``recommendation_status`` is the combined
    eligibility result documented in the API contract.
    """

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
    psu_assessment: PowerAssessment
    checks: tuple[RuleCheck, ...] = ()
    known_subtotal: Money | None = None
    missing_price_component_ids: tuple[str, ...] = ()
    stale_price_component_ids: tuple[str, ...] = ()
    incomparable_price_component_ids: tuple[str, ...] = ()
    spec_conflict_component_ids: tuple[str, ...] = ()
    recommendation_status: RecommendationStatus = RecommendationStatus.REVIEW

    def __post_init__(self) -> None:
        if not isinstance(self.id, str) or not self.id:
            raise ValueError("build id must be a non-empty string")
        object.__setattr__(self, "compatibility", CompatStatus(self.compatibility))
        object.__setattr__(self, "financial_status", FinancialStatus(self.financial_status))
        object.__setattr__(self, "currency", Currency(self.currency))
        object.__setattr__(
            self, "recommendation_status", RecommendationStatus(self.recommendation_status)
        )

        if self.compatibility == CompatStatus.INCOMPATIBLE:
            raise ValueError("an incompatible build must not be emitted as a configuration")
        if not isinstance(self.psu_assessment, PowerAssessment):
            raise TypeError("build psu_assessment must be a PowerAssessment")
        if self.psu_assessment.psu_component_id != self.psu.id:
            raise ValueError("psu assessment must reference the build psu")
        if self.psu_assessment.adequacy == PsuAdequacy.INSUFFICIENT:
            raise ValueError("a build with an insufficient psu must not be emitted")

        for field_name in ("ram", "storage", "compatibility_notes", "checks"):
            value = getattr(self, field_name)
            if not isinstance(value, tuple):
                object.__setattr__(self, field_name, tuple(value))

        for check in self.checks:
            if not isinstance(check, RuleCheck):
                raise TypeError("build checks must be RuleCheck instances")
            if check.rule == "psu":
                raise ValueError("psu adequacy is not a component compatibility check")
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
            "incomparable_price_component_ids",
            _unique_non_empty_ids(
                tuple(self.incomparable_price_component_ids),
                "incomparable_price_component_ids",
            ),
        )
        object.__setattr__(
            self,
            "spec_conflict_component_ids",
            _unique_non_empty_ids(
                tuple(self.spec_conflict_component_ids), "spec_conflict_component_ids"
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

        if self.recommendation_status == RecommendationStatus.RECOMMENDED:
            blocking_reasons = self._recommendation_blockers()
            if blocking_reasons:
                raise ValueError(
                    "a recommended build cannot have blockers: " + ", ".join(blocking_reasons)
                )

    @property
    def psu_adequacy(self) -> PsuAdequacy:
        return self.psu_assessment.adequacy

    @property
    def power_missing_component_ids(self) -> tuple[str, ...]:
        """Critical CPU/GPU components without published power data."""

        return self.psu_assessment.missing_component_ids

    def selected_components(self) -> tuple[Component, ...]:
        """Return every selected component exactly once, in a stable order."""

        return _unique_components(
            (
                self.cpu,
                self.motherboard,
                *self.ram,
                *self.storage,
                *((self.gpu,) if self.gpu is not None else ()),
                *((self.cooler,) if self.cooler is not None else ()),
                *((self.case,) if self.case is not None else ()),
                self.psu,
            )
        )

    def _recommendation_blockers(self) -> tuple[str, ...]:
        blockers: list[str] = []
        if self.compatibility != CompatStatus.CONFIRMED:
            blockers.append("component_compatibility")
        if self.psu_adequacy not in (
            PsuAdequacy.CONFIRMED,
            PsuAdequacy.ADEQUATE_BY_MODEL,
        ):
            blockers.append("psu_adequacy")
        if self.financial_status != FinancialStatus.WITHIN_BUDGET:
            blockers.append("financial_status")
        if self.total is None:
            blockers.append("total")
        if self.missing_price_component_ids:
            blockers.append("missing_price")
        if self.stale_price_component_ids:
            blockers.append("stale_price")
        if self.incomparable_price_component_ids:
            blockers.append("incomparable_price")
        if self.spec_conflict_component_ids:
            blockers.append("spec_conflict")
        return tuple(blockers)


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
