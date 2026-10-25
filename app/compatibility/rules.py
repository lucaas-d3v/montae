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


def _socket_tokens(value: str | None) -> frozenset[str]:
    """Normalize a socket list into comparable tokens.

    Catalog entries often use compound strings such as
    ``"LGA2066 / 2011-V3 / AM4"``. Only the documented tokens are accepted;
    an absent value never becomes a wildcard.
    """

    if value is None:
        return frozenset()
    tokens: set[str] = set()
    for part in value.replace(";", ",").replace("|", ",").replace("/", ",").split(","):
        token = part.strip().casefold()
        if not token:
            continue
        token = token.replace("intel", "").replace("amd", "").replace("socket", "")
        token = token.replace("cpu", "").replace("lga", "").replace("fc", "")
        token = token.replace("2011-v3", "20113").replace("2011v3", "20113")
        token = "".join(ch for ch in token if ch.isalnum())
        if token:
            tokens.add(token)
    return frozenset(tokens)


def _cooler_sockets(cooler: Component) -> frozenset[str]:
    values = [cooler.socket]
    values.extend(
        get_spec(cooler, key) for key in ("socket", "cpu_socket", "supported_sockets", "sockets")
    )
    tokens: set[str] = set()
    for value in values:
        tokens.update(_socket_tokens(value))
    return frozenset(tokens)


def _published_tdp(component: Component, keys: tuple[str, ...]) -> int | None:
    for key in keys:
        value = parse_non_negative_int(get_spec(component, key))
        if value is not None:
            return value
    return None


def check_cooler(cpu: Component | None, cooler: Component | None) -> CompatResult:
    if cpu is None or cooler is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "missing component for cooler check",
            "missing_component",
        )
    if cpu.component_type != ComponentType.CPU or cooler.component_type != ComponentType.COOLER:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "unexpected component types for cooler check",
            "unexpected_component_type",
        )

    cpu_sockets = _socket_tokens(cpu.socket)
    cooler_sockets = _cooler_sockets(cooler)
    if not cpu_sockets or not cooler_sockets:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "insufficient data for cooler socket compatibility",
            "missing_cooler_socket_data",
        )
    if cpu_sockets.isdisjoint(cooler_sockets):
        return CompatResult(
            CompatStatus.INCOMPATIBLE,
            "cooler socket mismatch",
            "cooler_socket_mismatch",
        )

    cpu_tdp = _published_tdp(cpu, ("tdp_watts", "power_draw_watts", "consumption_watts"))
    cooler_tdp = _published_tdp(
        cooler,
        ("tdp_watts", "max_tdp_watts", "cooling_capacity_watts", "supported_tdp_watts"),
    )
    if cpu_tdp is not None and cooler_tdp is not None and cooler_tdp < cpu_tdp:
        return CompatResult(
            CompatStatus.INCOMPATIBLE,
            "cooler thermal capacity is below the cpu tdp",
            "cooler_tdp_insufficient",
        )

    return CompatResult(CompatStatus.CONFIRMED, "cooler socket compatible", "cooler_socket_match")


_FORM_FACTOR_RANK = {
    "atx": 3,
    "micro_atx": 2,
    "mini_itx": 1,
    "mini_atx": 1,
    "flex_atx": 1,
}
_FORM_FACTOR_ALIASES = {
    "matx": "micro_atx",
    "microatx": "micro_atx",
    "uatx": "micro_atx",
    "itx": "mini_itx",
    "miniatx": "mini_atx",
    "flexatx": "flex_atx",
    "micro_atx": "micro_atx",
    "mini_itx": "mini_itx",
    "mini_atx": "mini_atx",
    "flex_atx": "flex_atx",
    "atx": "atx",
}


def _form_factor_tokens(value: str | None) -> frozenset[str]:
    if value is None:
        return frozenset()
    tokens: set[str] = set()
    normalized = value.replace(",", " ").replace("/", " ").replace(";", " ").replace("|", " ")
    for part in normalized.split():
        token = _normalized(part)
        if token is None:
            continue
        token = _FORM_FACTOR_ALIASES.get(token, token)
        if token in _FORM_FACTOR_RANK:
            tokens.add(token)
    return frozenset(tokens)


def check_case(motherboard: Component | None, case: Component | None) -> CompatResult:
    if motherboard is None or case is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "missing component for case check",
            "missing_component",
        )
    if (
        motherboard.component_type != ComponentType.MOTHERBOARD
        or case.component_type != ComponentType.CASE
    ):
        return CompatResult(
            CompatStatus.UNKNOWN,
            "unexpected component types for case check",
            "unexpected_component_type",
        )

    motherboard_form = get_spec(motherboard, "form_factor", "formfactor", "motherboard_form_factor")
    case_form = get_spec(
        case,
        "form_factor",
        "formfactor",
        "supported_form_factors",
        "motherboard_form_factors",
    )
    motherboard_tokens = _form_factor_tokens(motherboard_form)
    case_tokens = _form_factor_tokens(case_form)
    if not motherboard_tokens or not case_tokens:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "insufficient data for case compatibility",
            "missing_case_form_factor_data",
        )

    # A case that accepts ATX also accepts the smaller micro-ATX/mini-ITX
    # boards. The reverse is never assumed.
    largest_supported = max(_FORM_FACTOR_RANK[token] for token in case_tokens)
    if any(_FORM_FACTOR_RANK[token] <= largest_supported for token in motherboard_tokens):
        return CompatResult(
            CompatStatus.CONFIRMED, "case form factor compatible", "case_form_match"
        )
    return CompatResult(
        CompatStatus.INCOMPATIBLE,
        "case form factor incompatible",
        "case_form_mismatch",
    )


def check_gpu(gpu: Component | None) -> CompatResult:
    if gpu is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "missing gpu",
            "missing_gpu",
        )
    if gpu.component_type != ComponentType.GPU:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "unexpected component type for gpu check",
            "unexpected_component_type",
        )
    interface = get_spec(
        gpu,
        "interface",
        "bus",
        "bus_interface",
        "pcie_interface",
        "pcie_version",
    )
    if interface is None:
        return CompatResult(
            CompatStatus.UNKNOWN,
            "insufficient data for gpu interface",
            "missing_gpu_interface",
        )
    normalized = _normalized(interface) or ""
    if "pcie" in normalized or "pci_express" in normalized:
        return CompatResult(
            CompatStatus.CONFIRMED, "gpu uses a pci express interface", "gpu_interface_ok"
        )
    return CompatResult(
        CompatStatus.INCOMPATIBLE,
        "gpu interface is not pci express",
        "unsupported_gpu_interface",
    )


def cpu_has_integrated_graphics(cpu: Component) -> tuple[bool | None, str]:
    """Return ``(has_igpu, source)``; ``None`` means the data is unknown.

    Only explicit catalog flags are trusted. Product names and marketing text
    are deliberately not used as a substitute for a documented specification.
    """

    value = get_spec(cpu, "integrated_graphics", "igpu", "graphics", "video")
    if value is None:
        return None, "unknown"
    normalized = _normalized(value)
    if normalized in {"yes", "true", "1", "present", "available", "supported"}:
        return True, "spec"
    if normalized in {
        "no",
        "false",
        "0",
        "absent",
        "none",
        "not_available",
        "n/a",
        "na",
    }:
        return False, "spec"
    return None, "unknown"
