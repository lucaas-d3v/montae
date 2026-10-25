from __future__ import annotations

from collections.abc import Sequence

from app.compatibility.rules import get_spec, parse_non_negative_int
from app.domain.component import Component
from app.domain.enums import ComponentType, PowerValueBasis, PsuAdequacy
from app.domain.power import (
    CATEGORY_ALLOWANCE_WATTS,
    POWER_METHOD_VERSION,
    SAFETY_MARGIN_PERCENT,
    PowerAssessment,
    PowerComponentEstimate,
    required_watts,
)

POWER_SPEC_KEYS = ("power_draw_watts", "tdp_watts", "consumption_watts")
_PSU_WATTAGE_KEYS = ("wattage", "power_watts", "watts")


def _published_power(component: Component) -> tuple[int, str] | None:
    for key in POWER_SPEC_KEYS:
        raw = component.specs.get(key)
        watts = parse_non_negative_int(raw)
        if watts is not None:
            return watts, key
    return None


def _unknown_assessment(
    *,
    psu: Component | None,
    estimates: tuple[PowerComponentEstimate, ...],
    missing_ids: tuple[str, ...],
    published_watts: int,
    allowance_watts: int,
    subtotal_watts: int,
    margin_watts: int,
    total_required_watts: int,
    safety_margin_percent: int,
    reason: str,
    code: str,
) -> PowerAssessment:
    return PowerAssessment(
        psu_component_id=psu.id if psu is not None else None,
        psu_watts=None,
        estimates=estimates,
        missing_component_ids=missing_ids,
        published_watts=published_watts,
        allowance_watts=allowance_watts,
        subtotal_watts=subtotal_watts,
        safety_margin_percent=safety_margin_percent,
        safety_margin_watts=margin_watts,
        required_watts=total_required_watts,
        adequacy=PsuAdequacy.UNKNOWN,
        power_data_complete=not missing_ids,
        reason=reason,
        code=code,
    )


def evaluate_psu_adequacy(
    psu: Component | None,
    components: Sequence[Component],
    *,
    safety_margin_percent: int = SAFETY_MARGIN_PERCENT,
) -> PowerAssessment:
    """Assess PSU adequacy independently from component compatibility.

    Methodology (``psu-v1``):

    1. Every selected component except the PSU contributes either its explicit
       published power value or, for motherboard/RAM/storage/cooler/case/other,
       the documented category allowance.
    2. CPU and GPU have no allowance. Missing published values keep the
       assessment incomplete and therefore ``unknown``, unless the known lower
       bound plus margin already exceeds the nominal PSU wattage.
    3. A safety margin is added on top of the estimate and compared with the
       PSU's nominal wattage. No efficiency or transient figures are invented.

    A missing PSU wattage is always ``unknown``. An explicit lower bound above
    the PSU is ``insufficient`` even when other data is missing, because missing
    components can only add non-negative load.

    ``confirmed`` is deliberately never emitted by ``psu-v1``: every positive
    result is an estimate built from published values, category allowances and
    the planning margin. ``confirmed`` is reserved for direct evidence of power
    consumption or PSU behavior, which this model does not collect.
    """

    estimates: list[PowerComponentEstimate] = []
    missing_ids: list[str] = []
    published_watts = 0
    allowance_watts = 0

    for component in components:
        if component.component_type == ComponentType.PSU:
            continue
        published = _published_power(component)
        if published is not None:
            watts, key = published
            estimates.append(
                PowerComponentEstimate(
                    component_id=component.id,
                    component_type=component.component_type,
                    watts=watts,
                    basis=PowerValueBasis.PUBLISHED,
                    source=key,
                )
            )
            published_watts += watts
            continue

        allowance = CATEGORY_ALLOWANCE_WATTS.get(component.component_type)
        if allowance is not None:
            estimates.append(
                PowerComponentEstimate(
                    component_id=component.id,
                    component_type=component.component_type,
                    watts=allowance,
                    basis=PowerValueBasis.MODEL_ESTIMATE,
                    source="category_allowance",
                )
            )
            allowance_watts += allowance
            continue

        missing_ids.append(component.id)

    subtotal = published_watts + allowance_watts
    margin = (subtotal * safety_margin_percent + 99) // 100
    total_required = required_watts(subtotal, safety_margin_percent)
    estimate_tuple = tuple(estimates)
    missing_tuple = tuple(missing_ids)

    if psu is None:
        return _unknown_assessment(
            psu=None,
            estimates=estimate_tuple,
            missing_ids=missing_tuple,
            published_watts=published_watts,
            allowance_watts=allowance_watts,
            subtotal_watts=subtotal,
            margin_watts=margin,
            total_required_watts=total_required,
            safety_margin_percent=safety_margin_percent,
            reason="missing psu",
            code="missing_psu",
        )

    if psu.component_type != ComponentType.PSU:
        return _unknown_assessment(
            psu=psu,
            estimates=estimate_tuple,
            missing_ids=missing_tuple,
            published_watts=published_watts,
            allowance_watts=allowance_watts,
            subtotal_watts=subtotal,
            margin_watts=margin,
            total_required_watts=total_required,
            safety_margin_percent=safety_margin_percent,
            reason="unexpected component type for psu check",
            code="unexpected_component_type",
        )

    raw_wattage = get_spec(psu, *_PSU_WATTAGE_KEYS)
    if raw_wattage is None:
        return _unknown_assessment(
            psu=psu,
            estimates=estimate_tuple,
            missing_ids=missing_tuple,
            published_watts=published_watts,
            allowance_watts=allowance_watts,
            subtotal_watts=subtotal,
            margin_watts=margin,
            total_required_watts=total_required,
            safety_margin_percent=safety_margin_percent,
            reason="insufficient data for psu wattage",
            code="missing_psu_wattage",
        )

    psu_watts = parse_non_negative_int(raw_wattage)
    if psu_watts is None:
        return _unknown_assessment(
            psu=psu,
            estimates=estimate_tuple,
            missing_ids=missing_tuple,
            published_watts=published_watts,
            allowance_watts=allowance_watts,
            subtotal_watts=subtotal,
            margin_watts=margin,
            total_required_watts=total_required,
            safety_margin_percent=safety_margin_percent,
            reason="unparseable psu wattage",
            code="invalid_psu_wattage",
        )

    def assessment(
        adequacy: PsuAdequacy,
        reason: str,
        code: str,
    ) -> PowerAssessment:
        return PowerAssessment(
            psu_component_id=psu.id,
            psu_watts=psu_watts,
            estimates=estimate_tuple,
            missing_component_ids=missing_tuple,
            published_watts=published_watts,
            allowance_watts=allowance_watts,
            subtotal_watts=subtotal,
            safety_margin_percent=safety_margin_percent,
            safety_margin_watts=margin,
            required_watts=total_required,
            adequacy=adequacy,
            power_data_complete=not missing_tuple,
            reason=reason,
            code=code,
            method=POWER_METHOD_VERSION,
        )

    if psu_watts < total_required:
        qualifier = "lower-bound " if missing_tuple else ""
        return assessment(
            PsuAdequacy.INSUFFICIENT,
            (
                f"psu wattage {psu_watts} W is below the {qualifier}required "
                f"{total_required} W ({subtotal} W estimate + {safety_margin_percent}% headroom)"
            ),
            "psu_wattage_insufficient",
        )

    if missing_tuple:
        return assessment(
            PsuAdequacy.UNKNOWN,
            (
                "insufficient published power data for: "
                + ", ".join(missing_tuple)
                + "; the PSU cannot be confirmed"
            ),
            "missing_power_data",
        )

    return assessment(
        PsuAdequacy.ADEQUATE_BY_MODEL,
        (
            f"psu wattage {psu_watts} W meets the required {total_required} W "
            f"({subtotal} W estimate + {safety_margin_percent}% headroom)"
        ),
        "psu_wattage_sufficient",
    )
