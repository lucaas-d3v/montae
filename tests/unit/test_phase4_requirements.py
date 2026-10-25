from __future__ import annotations

from app.domain.enums import Currency, RecommendationStatus
from app.domain.mount import MountRequest
from app.mounting.generator import generate
from tests.helpers import make_standard_catalog


def request(**overrides: object) -> MountRequest:
    values: dict[str, object] = {"budget_cents": 10_000_000, "currency": Currency.BRL}
    values.update(overrides)
    return MountRequest(**values)


def test_cpu_without_integrated_graphics_requires_a_discrete_gpu() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "105", "integrated_graphics": "no"},
        include_gpu=True,
        gpu_specs={"power_draw_watts": "75", "interface": "PCIe 3.0 x16"},
    )

    result = generate(catalog, request())

    assert result.rejected == ()
    assert len(result.configs) == 1
    config = result.configs[0]
    assert config.gpu is not None
    assert config.gpu.id == "gpu1"
    assert config.recommendation_status is RecommendationStatus.RECOMMENDED
    assert config.id == "cpu1|mb1|ram1|st1|gpu1|cooler1|case1|psu1"


def test_unknown_integrated_graphics_without_a_gpu_is_rejected() -> None:
    catalog = make_standard_catalog(cpu_specs={"power_draw_watts": "105"})

    result = generate(catalog, request())

    assert result.configs == ()
    assert any(
        rejection.reason == "missing_required" and rejection.detail == "gpu"
        for rejection in result.rejected
    )


def test_unknown_integrated_graphics_with_a_gpu_still_selects_the_card() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "105"},
        include_gpu=True,
    )

    result = generate(catalog, request())

    assert result.configs
    assert all(config.gpu is not None for config in result.configs)


def test_cpu_with_confirmed_integrated_graphics_needs_no_discrete_gpu() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "65", "integrated_graphics": "yes"}
    )

    result = generate(catalog, request())

    assert result.configs
    assert result.configs[0].gpu is None


def test_gpu_without_documented_interface_is_a_review_not_a_recommendation() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "105", "integrated_graphics": "no"},
        include_gpu=True,
        gpu_specs={"power_draw_watts": "75"},
    )

    result = generate(catalog, request())

    assert len(result.configs) == 1
    config = result.configs[0]
    assert config.gpu is not None
    assert config.compatibility.value == "unknown"
    assert "insufficient data for gpu interface" in config.compatibility_notes
    assert config.recommendation_status is RecommendationStatus.REVIEW


def test_gpu_with_non_pci_express_interface_is_rejected() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "105", "integrated_graphics": "no"},
        include_gpu=True,
        gpu_specs={"power_draw_watts": "75", "interface": "AGP 8x"},
    )

    result = generate(catalog, request())

    assert result.configs == ()
    assert any(
        rejection.reason == "incompatible"
        and rejection.detail == "gpu interface is not pci express"
        for rejection in result.rejected
    )


def test_cooler_socket_mismatch_is_rejected() -> None:
    catalog = make_standard_catalog(cooler_specs={"socket": "AM4"})

    result = generate(catalog, request())

    assert result.configs == ()
    assert any(
        rejection.reason == "incompatible" and rejection.detail == "cooler socket mismatch"
        for rejection in result.rejected
    )


def test_case_incompatible_with_motherboard_is_rejected() -> None:
    catalog = make_standard_catalog(case_specs={"form_factor": "Mini-ITX"})

    result = generate(catalog, request())

    assert result.configs == ()
    assert any(
        rejection.reason == "incompatible" and rejection.detail == "case form factor incompatible"
        for rejection in result.rejected
    )


def test_total_includes_gpu_cooler_and_case() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "105", "integrated_graphics": "no"},
        include_gpu=True,
        prices={
            "cpu1": 100_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
            "gpu1": 50_000,
        },
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.total is not None
    assert config.total.amount_cents == 330_000
    assert {component.id for component in config.selected_components()} == {
        "cpu1",
        "mb1",
        "ram1",
        "st1",
        "gpu1",
        "cooler1",
        "case1",
        "psu1",
    }


def test_build_id_contains_every_selected_component() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "105", "integrated_graphics": "no"},
        include_gpu=True,
    )

    result = generate(catalog, request())

    for config in result.configs:
        stacked_ids = config.id.split("|")
        selected_ids = [component.id for component in config.selected_components()]
        assert stacked_ids == selected_ids
        assert len(stacked_ids) == len(set(stacked_ids))


def test_complete_recommended_configuration_has_every_required_component() -> None:
    result = generate(make_standard_catalog(), request())

    assert result.configs
    config = result.configs[0]
    assert config.cpu is not None
    assert config.motherboard is not None
    assert config.ram
    assert config.storage
    assert config.psu is not None
    assert config.cooler is not None
    assert config.case is not None
    assert config.gpu is None
    assert config.recommendation_status is RecommendationStatus.RECOMMENDED
    assert {check.rule for check in config.checks} == {
        "cpu_motherboard",
        "ram",
        "cooler",
        "case",
    }
