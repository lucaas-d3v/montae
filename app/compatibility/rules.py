from __future__ import annotations

from collections.abc import Sequence

from app.domain.compat import CompatResult
from app.domain.component import Component
from app.domain.enums import CompatStatus, ComponentType, Platform

# Explicit specification keys used to estimate power draw. No consumption value
# is guessed: when any selected component lacks one of these keys, the estimate
# is unknown and the PSU rule does not declare the PSU sufficient.
POWER_SPEC_KEYS = ("power_draw_watts", "tdp_watts", "consumption_watts")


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


def check_cpu_motherboard(
    cpu: Component | None,
    motherboard: Component | None,
) -> CompatResult:
    if cpu is None or motherboard is None:
        return CompatResult(CompatStatus.UNKNOWN, "missing component for socket check")
    if (
        cpu.component_type != ComponentType.CPU
        or motherboard.component_type != ComponentType.MOTHERBOARD
    ):
        return CompatResult(
            CompatStatus.UNKNOWN, "unexpected component types for cpu/motherboard check"
        )

    if cpu.socket is not None and motherboard.socket is not None:
        if cpu.socket == motherboard.socket:
            return CompatResult(CompatStatus.CONFIRMED, "socket match")
        return CompatResult(CompatStatus.INCOMPATIBLE, "socket mismatch")

    # Platform is only a fallback when both sides have a known platform.
    if cpu.platform != Platform.UNKNOWN and motherboard.platform != Platform.UNKNOWN:
        if cpu.platform == motherboard.platform:
            return CompatResult(CompatStatus.CONFIRMED, "platform match")
        return CompatResult(CompatStatus.INCOMPATIBLE, "platform mismatch")

    return CompatResult(CompatStatus.UNKNOWN, "insufficient data for socket/platform")


def check_ram(
    motherboard: Component | None,
    ram_list: Sequence[Component],
) -> CompatResult:
    if motherboard is None:
        return CompatResult(CompatStatus.UNKNOWN, "missing motherboard")

    ram_components = tuple(r for r in ram_list if r.component_type == ComponentType.RAM)
    if not ram_components:
        return CompatResult(CompatStatus.UNKNOWN, "no ram provided")

    motherboard_ram_type = get_spec(motherboard, "ram_type", "memory_type")
    if motherboard_ram_type is None:
        return CompatResult(CompatStatus.UNKNOWN, "insufficient data for memory compatibility")

    for ram in ram_components:
        ram_type = get_spec(ram, "ram_type", "memory_type", "type")
        if ram_type is None:
            return CompatResult(CompatStatus.UNKNOWN, "insufficient data for ram type")
        if not _eq_ignore_case(motherboard_ram_type, ram_type):
            return CompatResult(CompatStatus.INCOMPATIBLE, "memory type mismatch")

    motherboard_slots = get_spec(motherboard, "ram_slots", "memory_slots")
    slots = parse_non_negative_int(motherboard_slots)
    if slots is not None and len(ram_components) > slots:
        return CompatResult(CompatStatus.INCOMPATIBLE, "exceeds memory slots")

    return CompatResult(CompatStatus.CONFIRMED, "ram type/slots compatible")


def measure_power_draw_watts(components: Sequence[Component]) -> int | None:
    """Return the sum of explicit power draw values, or ``None`` if incomplete.

    Every component passed to this function must declare its power draw. This
    is intentionally conservative: the engine never invents consumption for a
    CPU, GPU, or any other component.
    """
    total = 0
    if not components:
        return None
    for component in components:
        raw = get_spec(component, *POWER_SPEC_KEYS)
        watts = parse_non_negative_int(raw)
        if watts is None:
            return None
        total += watts
    return total


def check_psu(psu: Component | None, total_watt_estimate: int | None) -> CompatResult:
    if psu is None:
        return CompatResult(CompatStatus.UNKNOWN, "missing psu")
    if psu.component_type != ComponentType.PSU:
        return CompatResult(CompatStatus.UNKNOWN, "unexpected component type for psu check")

    raw_wattage = get_spec(psu, "wattage", "power_watts", "watts")
    if raw_wattage is None:
        return CompatResult(CompatStatus.UNKNOWN, "insufficient data for psu")

    psu_watts = parse_non_negative_int(raw_wattage)
    if psu_watts is None:
        return CompatResult(CompatStatus.UNKNOWN, "unparseable psu wattage")

    if total_watt_estimate is None:
        return CompatResult(CompatStatus.UNKNOWN, "insufficient data for power draw estimate")

    if psu_watts < total_watt_estimate:
        return CompatResult(CompatStatus.INCOMPATIBLE, "psu wattage insufficient")
    return CompatResult(CompatStatus.CONFIRMED, "psu wattage sufficient")
