from __future__ import annotations

from collections.abc import Sequence

from app.domain.compat import CompatResult
from app.domain.component import Component
from app.domain.enums import CompatStatus, ComponentType, Platform

# Explicit specification keys used to estimate power draw. No consumption value
# is guessed: when any selected component lacks one of these keys, the estimate
# is unknown and the PSU rule does not declare the PSU sufficient.
POWER_SPEC_KEYS = ("power_draw_watts", "tdp_watts", "consumption_watts")
_ECC_REGISTERED_VALUES = {
    "registered",
    "reg_ecc",
    "ecc_registered",
    "rdimm",
}
_ECC_REGISTERED_SUPPORT_VALUES = {
    "registered",
    "registered_and_unbuffered",
    "reg_ecc",
    "ecc_registered",
}


def get_spec(component: Component, *keys: str) -> str | None:
    for key in keys:
        value = component.specs.get(key)
        if value is not None:
            return value
    return None


def parse_non_negative_int(value: str | None) -> int | None:
    if value is None:
        return None
    try:
        parsed = int(value)
    except (TypeError, ValueError):
        return None
    if parsed < 0:
        return None
    return parsed


def _eq_ignore_case(left: str, right: str) -> bool:
    return left.casefold() == right.casefold()


def _normalized(value: str | None) -> str | None:
    if value is None:
        return None
    normalized = value.strip().casefold().replace("-", "_").replace(" ", "_")
    if normalized in {"", "unknown", "unverified", "not_documented"}:
        return None
    return normalized


def check_cpu_motherboard(
    cpu: Component | None,
    motherboard: Component | None,
) -> CompatResult:
    if cpu is None or motherboard is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "missing component for socket check",
            "missing_component",
        )
    if (
        cpu.component_type != ComponentType.CPU
        or motherboard.component_type != ComponentType.MOTHERBOARD
    ):
        return CompatResult(
            CompatStatus.UNKNOWN,
            "unexpected component types for cpu/motherboard check",
            "unexpected_component_type",
        )

    if cpu.socket is not None and motherboard.socket is not None:
        if cpu.socket == motherboard.socket:
            return CompatResult(CompatStatus.CONFIRMED, "socket match", "socket_match")
        return CompatResult(CompatStatus.INCOMPATIBLE, "socket mismatch", "socket_mismatch")

    # Platform is only a fallback when both sides have a known platform.
    if cpu.platform != Platform.UNKNOWN and motherboard.platform != Platform.UNKNOWN:
        if cpu.platform == motherboard.platform:
            return CompatResult(CompatStatus.CONFIRMED, "platform match", "platform_match")
        return CompatResult(CompatStatus.INCOMPATIBLE, "platform mismatch", "platform_mismatch")

    return CompatResult(
        CompatStatus.UNKNOWN,
        "insufficient data for socket/platform",
        "missing_socket_data",
    )


def check_ram(
    motherboard: Component | None,
    ram_list: Sequence[Component],
) -> CompatResult:
    if motherboard is None:
        return CompatResult(CompatStatus.UNKNOWN, "missing motherboard", "missing_motherboard")

    ram_components = tuple(r for r in ram_list if r.component_type == ComponentType.RAM)
    if not ram_components:
        return CompatResult(CompatStatus.UNKNOWN, "no ram provided", "missing_ram")

    motherboard_ram_type = get_spec(motherboard, "ram_type", "memory_type")
    if motherboard_ram_type is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "insufficient data for memory compatibility",
            "missing_memory_type",
        )

    for ram in ram_components:
        ram_type = get_spec(ram, "ram_type", "memory_type", "type")
        if ram_type is None:
            return CompatResult(
                CompatStatus.UNKNOWN,
                "insufficient data for ram type",
                "missing_ram_type",
            )
        if not _eq_ignore_case(motherboard_ram_type, ram_type):
            return CompatResult(
                CompatStatus.INCOMPATIBLE,
                "memory type mismatch",
                "memory_type_mismatch",
            )

    motherboard_slots = get_spec(motherboard, "ram_slots", "memory_slots")
    slots = parse_non_negative_int(motherboard_slots)
    if slots is not None and len(ram_components) > slots:
        return CompatResult(
            CompatStatus.INCOMPATIBLE,
            "exceeds memory slots",
            "memory_slots_exceeded",
        )

    # Registered ECC (RDIMM) is not interchangeable with ordinary UDIMM.
    # Only declare it compatible when the motherboard explicitly documents
    # support; otherwise keep the result unknown instead of guessing.
    for ram in ram_components:
        ecc_type = _normalized(get_spec(ram, "ecc_type", "ecc"))
        if ecc_type not in _ECC_REGISTERED_VALUES:
            continue
        motherboard_ecc_support = _normalized(get_spec(motherboard, "ecc_support"))
        if motherboard_ecc_support is None:
            return CompatResult(
                CompatStatus.UNKNOWN,
                "insufficient data for ecc support",
                "missing_ecc_support",
            )
        if motherboard_ecc_support not in _ECC_REGISTERED_SUPPORT_VALUES:
            return CompatResult(
                CompatStatus.INCOMPATIBLE,
                "registered ecc is not supported by motherboard",
                "ecc_not_supported",
            )

    return CompatResult(
        CompatStatus.CONFIRMED,
        "ram type/slots compatible",
        "ram_compatible",
    )


def power_draw_breakdown(
    components: Sequence[Component],
) -> tuple[int, tuple[Component, ...]]:
    """Return known watts and the components lacking explicit power data.

    The sum is only a lower bound when ``missing`` is non-empty. A negative or
    unparseable value is treated as missing, never as zero.
    """

    total = 0
    missing: list[Component] = []
    for component in components:
        raw = get_spec(component, *POWER_SPEC_KEYS)
        watts = parse_non_negative_int(raw)
        if watts is None:
            missing.append(component)
            continue
        total += watts
    return total, tuple(missing)


def measure_power_draw_watts(components: Sequence[Component]) -> int | None:
    """Return the sum of explicit power draw values, or ``None`` if incomplete.

    Every component passed to this function must declare its power draw. This
    is intentionally conservative: the engine never invents consumption for a
    CPU, GPU, or any other component.
    """
    if not components:
        return None
    total, missing = power_draw_breakdown(components)
    if missing:
        return None
    return total


def check_psu(psu: Component | None, total_watt_estimate: int | None) -> CompatResult:
    if psu is None:
        return CompatResult(CompatStatus.UNKNOWN, "missing psu", "missing_psu")
    if psu.component_type != ComponentType.PSU:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "unexpected component type for psu check",
            "unexpected_component_type",
        )

    raw_wattage = get_spec(psu, "wattage", "power_watts", "watts")
    if raw_wattage is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "insufficient data for psu",
            "missing_psu_wattage",
        )

    psu_watts = parse_non_negative_int(raw_wattage)
    if psu_watts is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "unparseable psu wattage",
            "invalid_psu_wattage",
        )

    if total_watt_estimate is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "insufficient data for power draw estimate",
            "missing_power_data",
        )

    if psu_watts < total_watt_estimate:
        return CompatResult(
            CompatStatus.INCOMPATIBLE,
            "psu wattage insufficient",
            "psu_wattage_insufficient",
        )
    return CompatResult(
        CompatStatus.CONFIRMED,
        "psu wattage sufficient",
        "psu_wattage_sufficient",
    )


def evaluate_psu(
    psu: Component | None,
    components: Sequence[Component],
) -> tuple[CompatResult, tuple[Component, ...]]:
    """Evaluate a PSU against the selected components.

    Returns the rule result and the components whose power draw is unknown.
    Known consumption may already exceed the PSU wattage even when other
    components are missing; that case is rejected because missing components
    can only add non-negative consumption.
    """

    if psu is None:
        return CompatResult(CompatStatus.UNKNOWN, "missing psu", "missing_psu"), ()
    if psu.component_type != ComponentType.PSU:
        return (
            CompatResult(
                CompatStatus.UNKNOWN,
                "unexpected component type for psu check",
                "unexpected_component_type",
            ),
            (),
        )

    raw_wattage = get_spec(psu, "wattage", "power_watts", "watts")
    if raw_wattage is None:
        return (
            CompatResult(
                CompatStatus.UNKNOWN,
                "insufficient data for psu",
                "missing_psu_wattage",
            ),
            (),
        )
    psu_watts = parse_non_negative_int(raw_wattage)
    if psu_watts is None:
        return (
            CompatResult(
                CompatStatus.UNKNOWN,
                "unparseable psu wattage",
                "invalid_psu_wattage",
            ),
            (),
        )

    known_watts, missing = power_draw_breakdown(components)
    if psu_watts < known_watts:
        return (
            CompatResult(
                CompatStatus.INCOMPATIBLE,
                "psu wattage insufficient",
                "psu_wattage_insufficient",
            ),
            missing,
        )
    if missing:
        return (
            CompatResult(
                CompatStatus.UNKNOWN,
                "insufficient data for power draw estimate",
                "missing_power_data",
            ),
            missing,
        )
    return (
        CompatResult(
            CompatStatus.CONFIRMED,
            "psu wattage sufficient",
            "psu_wattage_sufficient",
        ),
        (),
    )
