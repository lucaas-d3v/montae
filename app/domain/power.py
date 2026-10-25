from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from types import MappingProxyType

from app.domain.enums import ComponentType, PowerValueBasis, PsuAdequacy

# Power methodology version. Increment when allowances, margin, or comparison
# semantics change so stored/returned assessments can be interpreted.
POWER_METHOD_VERSION = "psu-v1"

# Safety headroom applied on top of the estimated DC load. This is not a
# measurement of any product; it is a documented planning rule.
SAFETY_MARGIN_PERCENT = 30

# Rest-of-system allowances for components whose pages do not publish a
# consumption figure. These are model estimates, never product specifications.
# CPU and GPU have no default: an unknown CPU/GPU draw keeps the assessment
# incomplete instead of silently assuming a value that can dominate the build.
CATEGORY_ALLOWANCE_WATTS: Mapping[ComponentType, int] = MappingProxyType(
    {
        ComponentType.MOTHERBOARD: 30,
        ComponentType.RAM: 5,
        ComponentType.STORAGE: 5,
        ComponentType.COOLER: 5,
        ComponentType.CASE: 5,
        ComponentType.OTHER: 5,
    }
)

CRITICAL_POWER_COMPONENT_TYPES = frozenset({ComponentType.CPU, ComponentType.GPU})


def _require_non_negative_int(value: int, field_name: str) -> None:
    if isinstance(value, bool) or not isinstance(value, int):
        raise TypeError(f"{field_name} must be an integer")
    if value < 0:
        raise ValueError(f"{field_name} must not be negative")


def required_watts(subtotal_watts: int, safety_margin_percent: int) -> int:
    """Return the estimated load plus the rounded-up safety margin."""

    _require_non_negative_int(subtotal_watts, "subtotal_watts")
    _require_non_negative_int(safety_margin_percent, "safety_margin_percent")
    if safety_margin_percent > 1000:
        raise ValueError("safety_margin_percent must not exceed 1000")
    margin = (subtotal_watts * safety_margin_percent + 99) // 100
    return subtotal_watts + margin


@dataclass(frozen=True, slots=True)
class PowerComponentEstimate:
    """Power value contributed by one selected component.

    ``basis`` is ``published`` when the catalog has an explicit
    ``power_draw_watts``/``tdp_watts``/``consumption_watts`` value. It is
    ``model_estimate`` when the documented category allowance was used.
    """

    component_id: str
    component_type: ComponentType
    watts: int
    basis: PowerValueBasis
    source: str

    def __post_init__(self) -> None:
        if not isinstance(self.component_id, str) or not self.component_id.strip():
            raise ValueError("power estimate component_id must be a non-empty string")
        object.__setattr__(self, "component_type", ComponentType(self.component_type))
        object.__setattr__(self, "basis", PowerValueBasis(self.basis))
        _require_non_negative_int(self.watts, "power estimate watts")
        if not isinstance(self.source, str) or not self.source.strip():
            raise ValueError("power estimate source must be a non-empty string")


@dataclass(frozen=True, slots=True)
class PowerAssessment:
    """Independent PSU adequacy assessment for one build.

    ``required_watts`` is computed from ``subtotal_watts`` plus the safety
    margin. When ``power_data_complete`` is false, it is a lower bound because
    at least one CPU/GPU has no published value; ``missing_component_ids`` names
    those components.
    """

    psu_component_id: str | None
    psu_watts: int | None
    estimates: tuple[PowerComponentEstimate, ...]
    missing_component_ids: tuple[str, ...]
    published_watts: int
    allowance_watts: int
    subtotal_watts: int
    safety_margin_percent: int
    safety_margin_watts: int
    required_watts: int | None
    adequacy: PsuAdequacy
    power_data_complete: bool
    reason: str
    code: str
    method: str = POWER_METHOD_VERSION

    def __post_init__(self) -> None:
        if self.psu_component_id is not None and (
            not isinstance(self.psu_component_id, str) or not self.psu_component_id.strip()
        ):
            raise ValueError("psu_component_id must be a non-empty string or None")
        if self.psu_watts is not None:
            _require_non_negative_int(self.psu_watts, "psu_watts")

        object.__setattr__(self, "estimates", tuple(self.estimates))
        object.__setattr__(self, "missing_component_ids", tuple(self.missing_component_ids))
        for estimate in self.estimates:
            if not isinstance(estimate, PowerComponentEstimate):
                raise TypeError("power estimates must be PowerComponentEstimate instances")
        for component_id in self.missing_component_ids:
            if not isinstance(component_id, str) or not component_id.strip():
                raise ValueError("missing power component ids must be non-empty strings")

        for field_name in (
            "published_watts",
            "allowance_watts",
            "subtotal_watts",
            "safety_margin_percent",
            "safety_margin_watts",
        ):
            _require_non_negative_int(getattr(self, field_name), field_name)
        if self.required_watts is not None:
            _require_non_negative_int(self.required_watts, "required_watts")

        object.__setattr__(self, "adequacy", PsuAdequacy(self.adequacy))
        if not isinstance(self.power_data_complete, bool):
            raise TypeError("power_data_complete must be a boolean")
        if not isinstance(self.reason, str) or not self.reason.strip():
            raise ValueError("power assessment reason must be a non-empty string")
        if not isinstance(self.code, str) or not self.code.strip():
            raise ValueError("power assessment code must be a non-empty string")
        if not isinstance(self.method, str) or not self.method.strip():
            raise ValueError("power assessment method must be a non-empty string")
