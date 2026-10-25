from __future__ import annotations

import pytest

from app.compatibility.rules import (
    check_case,
    check_cooler,
    check_cpu_motherboard,
    check_gpu,
    check_ram,
    cpu_has_integrated_graphics,
    parse_non_negative_int,
)
from app.domain.enums import CompatStatus, ComponentType, Platform
from tests.helpers import make_component


def test_cpu_motherboard_socket_match_is_confirmed() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5", platform=Platform.AMD_AM5)
    motherboard = make_component(
        "mb1", ComponentType.MOTHERBOARD, socket="AM5", platform=Platform.AMD_AM5
    )

    result = check_cpu_motherboard(cpu, motherboard)

    assert result.status is CompatStatus.CONFIRMED
    assert result.reason == "socket match"


def test_cpu_motherboard_socket_mismatch_is_incompatible() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM4", platform=Platform.AMD_AM4)
    motherboard = make_component(
        "mb1", ComponentType.MOTHERBOARD, socket="AM5", platform=Platform.AMD_AM5
    )

    result = check_cpu_motherboard(cpu, motherboard)

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.reason == "socket mismatch"


def test_cpu_motherboard_socket_comparison_is_case_sensitive_like_legacy() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="am5")
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, socket="AM5")

    result = check_cpu_motherboard(cpu, motherboard)

    assert result.status is CompatStatus.INCOMPATIBLE


def test_cpu_motherboard_platform_fallback_match() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, platform=Platform.INTEL_LGA1700)
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, platform=Platform.INTEL_LGA1700)

    result = check_cpu_motherboard(cpu, motherboard)

    assert result.status is CompatStatus.CONFIRMED
    assert result.reason == "platform match"


def test_cpu_motherboard_platform_fallback_mismatch() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, platform=Platform.AMD_AM4)
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, platform=Platform.AMD_AM5)

    result = check_cpu_motherboard(cpu, motherboard)

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.reason == "platform mismatch"


def test_cpu_motherboard_without_socket_or_platform_is_unknown() -> None:
    cpu = make_component("cpu1", ComponentType.CPU)
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD)

    result = check_cpu_motherboard(cpu, motherboard)

    assert result.status is CompatStatus.UNKNOWN
    assert result.reason == "insufficient data for socket/platform"


def test_cpu_motherboard_missing_component_is_unknown() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5")

    assert check_cpu_motherboard(cpu, None).status is CompatStatus.UNKNOWN
    assert check_cpu_motherboard(None, cpu).status is CompatStatus.UNKNOWN


def test_cpu_motherboard_wrong_types_are_unknown() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5")
    ram = make_component("ram1", ComponentType.RAM, socket="AM5")

    result = check_cpu_motherboard(cpu, ram)

    assert result.status is CompatStatus.UNKNOWN
    assert result.reason == "unexpected component types for cpu/motherboard check"


def test_ram_type_match_is_case_insensitive() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR5"})
    ram = make_component("ram1", ComponentType.RAM, specs={"ram_type": "ddr5"})

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.CONFIRMED
    assert result.reason == "ram type/slots compatible"


def test_ram_type_mismatch_is_incompatible() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR5"})
    ram = make_component("ram1", ComponentType.RAM, specs={"ram_type": "DDR4"})

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.reason == "memory type mismatch"


def test_ram_type_alias_memory_type_is_supported() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"memory_type": "DDR4"})
    ram = make_component("ram1", ComponentType.RAM, specs={"type": "DDR4"})

    assert check_ram(motherboard, (ram,)).status is CompatStatus.CONFIRMED


def test_ram_without_type_is_unknown() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR5"})
    ram = make_component("ram1", ComponentType.RAM)

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.UNKNOWN
    assert result.reason == "insufficient data for ram type"


def test_motherboard_without_ram_type_is_unknown() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD)
    ram = make_component("ram1", ComponentType.RAM, specs={"ram_type": "DDR5"})

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.UNKNOWN
    assert result.reason == "insufficient data for memory compatibility"


def test_ram_slots_are_checked() -> None:
    motherboard = make_component(
        "mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR5", "ram_slots": "1"}
    )
    ram1 = make_component("ram1", ComponentType.RAM, specs={"ram_type": "DDR5"})
    ram2 = make_component("ram2", ComponentType.RAM, specs={"ram_type": "DDR5"})

    result = check_ram(motherboard, (ram1, ram2))

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.reason == "exceeds memory slots"


def test_invalid_slot_value_is_ignored_like_legacy() -> None:
    motherboard = make_component(
        "mb1",
        ComponentType.MOTHERBOARD,
        specs={"ram_type": "DDR5", "ram_slots": "many"},
    )
    rams = tuple(
        make_component(f"ram{index}", ComponentType.RAM, specs={"ram_type": "DDR5"})
        for index in range(5)
    )

    assert check_ram(motherboard, rams).status is CompatStatus.CONFIRMED


def test_ram_check_without_ram_or_motherboard_is_unknown() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD)
    ram = make_component("ram1", ComponentType.RAM, specs={"ram_type": "DDR5"})

    assert check_ram(None, (ram,)).status is CompatStatus.UNKNOWN
    assert check_ram(motherboard, ()).status is CompatStatus.UNKNOWN


def test_ram_check_ignores_non_ram_components() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR5"})
    storage = make_component("st1", ComponentType.STORAGE)

    result = check_ram(motherboard, (storage,))

    assert result.status is CompatStatus.UNKNOWN
    assert result.reason == "no ram provided"


@pytest.mark.parametrize(
    ("raw", "expected"),
    [("650", 650), ("0", 0), ("-1", None), ("abc", None), (None, None)],
)
def test_parse_non_negative_int(raw: str | None, expected: int | None) -> None:
    assert parse_non_negative_int(raw) == expected


def test_registered_ecc_is_confirmed_only_when_motherboard_documents_support() -> None:
    motherboard = make_component(
        "mb1",
        ComponentType.MOTHERBOARD,
        specs={"ram_type": "DDR4", "ecc_support": "registered_and_unbuffered"},
    )
    ram = make_component(
        "ram1",
        ComponentType.RAM,
        specs={"ram_type": "DDR4", "ecc_type": "registered"},
    )

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.CONFIRMED
    assert result.code == "ram_compatible"


def test_registered_ecc_without_documented_support_is_unknown() -> None:
    motherboard = make_component(
        "mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR4", "ram_slots": "4"}
    )
    ram = make_component(
        "ram1",
        ComponentType.RAM,
        specs={"ram_type": "DDR4", "ecc_type": "registered"},
    )

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.UNKNOWN
    assert result.reason == "insufficient data for ecc support"
    assert result.code == "missing_ecc_support"


def test_registered_ecc_with_explicitly_unsupported_board_is_incompatible() -> None:
    motherboard = make_component(
        "mb1",
        ComponentType.MOTHERBOARD,
        specs={"ram_type": "DDR4", "ecc_support": "unbuffered"},
    )
    ram = make_component(
        "ram1",
        ComponentType.RAM,
        specs={"ram_type": "DDR4", "ecc_type": "registered"},
    )

    result = check_ram(motherboard, (ram,))

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.reason == "registered ecc is not supported by motherboard"


def test_non_ecc_ram_does_not_require_ecc_support() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"ram_type": "DDR4"})
    ram = make_component(
        "ram1",
        ComponentType.RAM,
        specs={"ram_type": "DDR4", "ecc_type": "non_ecc"},
    )

    assert check_ram(motherboard, (ram,)).status is CompatStatus.CONFIRMED


def test_missing_power_specs_do_not_erase_component_compatibility() -> None:
    cpu = make_component(
        "cpu1",
        ComponentType.CPU,
        socket="LGA2011-3",
        platform=Platform.INTEL_XEON_LGA2011_3,
    )
    motherboard = make_component(
        "mb1",
        ComponentType.MOTHERBOARD,
        socket="LGA2011-3",
        platform=Platform.INTEL_X99,
        specs={"ram_type": "DDR4", "ram_slots": "2"},
    )
    ram = make_component("ram1", ComponentType.RAM, specs={"ram_type": "DDR4"})

    cpu_motherboard = check_cpu_motherboard(cpu, motherboard)
    memory = check_ram(motherboard, (ram,))

    assert cpu_motherboard.status is CompatStatus.CONFIRMED
    assert memory.status is CompatStatus.CONFIRMED


def test_cooler_socket_list_with_lga2011_v3_matches_xeon_socket() -> None:
    cpu = make_component(
        "cpu1",
        ComponentType.CPU,
        socket="LGA2011-3",
        specs={"tdp_watts": "105"},
    )
    cooler = make_component(
        "cooler1",
        ComponentType.COOLER,
        specs={
            "socket": "Intel 2066 / 2011-V3 / LGA 1200; AMD AM4",
            "cooling_capacity_watts": "180",
        },
    )

    result = check_cooler(cpu, cooler)

    assert result.status is CompatStatus.CONFIRMED
    assert result.code == "cooler_socket_match"


def test_cooler_socket_mismatch_is_incompatible() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5")
    cooler = make_component("cooler1", ComponentType.COOLER, socket="LGA2011-3")

    result = check_cooler(cpu, cooler)

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.code == "cooler_socket_mismatch"


def test_cooler_without_documented_socket_is_unknown() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5")
    cooler = make_component("cooler1", ComponentType.COOLER)

    result = check_cooler(cpu, cooler)

    assert result.status is CompatStatus.UNKNOWN
    assert result.code == "missing_cooler_socket_data"


def test_cooler_thermal_capacity_below_cpu_tdp_is_incompatible() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5", specs={"tdp_watts": "120"})
    cooler = make_component(
        "cooler1",
        ComponentType.COOLER,
        socket="AM5",
        specs={"cooling_capacity_watts": "90"},
    )

    result = check_cooler(cpu, cooler)

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.code == "cooler_tdp_insufficient"


def test_missing_cooler_capacity_does_not_downgrade_a_documented_socket_match() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, socket="AM5", specs={"tdp_watts": "120"})
    cooler = make_component("cooler1", ComponentType.COOLER, socket="AM5")

    assert check_cooler(cpu, cooler).status is CompatStatus.CONFIRMED


def test_case_accepting_atx_also_accepts_micro_atx_board() -> None:
    motherboard = make_component(
        "mb1", ComponentType.MOTHERBOARD, specs={"form_factor": "Micro-ATX"}
    )
    case = make_component("case1", ComponentType.CASE, specs={"form_factor": "ATX, Micro-ATX"})

    result = check_case(motherboard, case)

    assert result.status is CompatStatus.CONFIRMED
    assert result.code == "case_form_match"


def test_small_case_does_not_accept_larger_board() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"form_factor": "ATX"})
    case = make_component("case1", ComponentType.CASE, specs={"form_factor": "Mini-ITX"})

    result = check_case(motherboard, case)

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.code == "case_form_mismatch"


def test_case_without_documented_form_factor_is_unknown() -> None:
    motherboard = make_component("mb1", ComponentType.MOTHERBOARD, specs={"form_factor": "ATX"})
    case = make_component("case1", ComponentType.CASE)

    result = check_case(motherboard, case)

    assert result.status is CompatStatus.UNKNOWN
    assert result.code == "missing_case_form_factor_data"


def test_gpu_with_pci_express_interface_is_confirmed() -> None:
    gpu = make_component("gpu1", ComponentType.GPU, specs={"interface": "PCIe 3.0 x16"})

    result = check_gpu(gpu)

    assert result.status is CompatStatus.CONFIRMED
    assert result.code == "gpu_interface_ok"


def test_gpu_without_documented_interface_is_unknown() -> None:
    gpu = make_component("gpu1", ComponentType.GPU)

    result = check_gpu(gpu)

    assert result.status is CompatStatus.UNKNOWN
    assert result.code == "missing_gpu_interface"


def test_gpu_with_non_pci_express_interface_is_incompatible() -> None:
    gpu = make_component("gpu1", ComponentType.GPU, specs={"interface": "AGP 8x"})

    result = check_gpu(gpu)

    assert result.status is CompatStatus.INCOMPATIBLE
    assert result.code == "unsupported_gpu_interface"


@pytest.mark.parametrize(
    ("value", "expected"),
    [
        ("yes", True),
        ("true", True),
        ("no", False),
        ("false", False),
        ("n/a", False),
    ],
)
def test_integrated_graphics_uses_explicit_spec(value: str, expected: bool) -> None:
    cpu = make_component("cpu1", ComponentType.CPU, specs={"integrated_graphics": value})

    assert cpu_has_integrated_graphics(cpu) == (expected, "spec")


def test_integrated_graphics_is_unknown_without_explicit_spec() -> None:
    cpu = make_component("cpu1", ComponentType.CPU, name="CPU with Radeon Graphics")

    assert cpu_has_integrated_graphics(cpu) == (None, "unknown")
