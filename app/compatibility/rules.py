from __future__ import annotations

from collections.abc import Sequence

from app.domain.compat import CompatResult
from app.domain.component import Component
from app.domain.enums import CompatStatus, ComponentType, Platform

# Explicit specification keys used to estimate power draw live in
# ``app.compatibility.power``; this module only checks component compatibility.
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
