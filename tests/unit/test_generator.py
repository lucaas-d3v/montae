from __future__ import annotations

import pytest

from app.catalog.catalog import Catalog
from app.domain.enums import (
    CompatStatus,
    ComponentType,
    Currency,
    FinancialStatus,
    Platform,
    PsuAdequacy,
    RecommendationStatus,
)
from app.domain.mount import MountRequest
from app.mounting.errors import UnsupportedMountOptionError
from app.mounting.generator import generate
from tests.helpers import make_component, make_price, make_standard_catalog

BUDGET = 1_000_000


def request(**overrides: object) -> MountRequest:
    values: dict[str, object] = {"budget_cents": BUDGET, "currency": Currency.BRL}
    values.update(overrides)
    return MountRequest(**values)  # type: ignore[arg-type]


def test_valid_build_has_exact_total_and_confirmed_compatibility() -> None:
    result = generate(make_standard_catalog(), request())

    assert len(result.configs) == 1
    config = result.configs[0]
    assert config.id == "cpu1|mb1|ram1|st1|cooler1|case1|psu1"
    assert config.cpu.id == "cpu1"
    assert config.motherboard.id == "mb1"
    assert [component.id for component in config.ram] == ["ram1"]
    assert [component.id for component in config.storage] == ["st1"]
    assert config.gpu is None  # iGPU confirmed
    assert config.cooler is not None
    assert config.case is not None
    assert config.compatibility is CompatStatus.CONFIRMED
    assert config.compatibility_notes == ()
    assert config.total is not None
    assert config.total.amount_cents == 280_000
    assert config.total.currency is Currency.BRL
    assert config.currency is Currency.BRL
    assert config.financial_status is FinancialStatus.WITHIN_BUDGET
    assert config.known_subtotal == config.total
    assert config.missing_price_component_ids == ()
    assert config.stale_price_component_ids == ()
    assert config.power_missing_component_ids == ()
    assert config.psu_adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert config.psu_assessment.method == "psu-v1"
    assert config.recommendation_status is RecommendationStatus.RECOMMENDED
    assert [(check.rule, check.status) for check in config.checks] == [
        ("cpu_motherboard", CompatStatus.CONFIRMED),
        ("ram", CompatStatus.CONFIRMED),
        ("cooler", CompatStatus.CONFIRMED),
        ("case", CompatStatus.CONFIRMED),
    ]
    assert result.rejected == ()
    assert result.limit_reached is False


def test_budget_boundary_is_inclusive() -> None:
    result = generate(make_standard_catalog(), request(budget_cents=280_000))

    assert result.configs[0].financial_status is FinancialStatus.WITHIN_BUDGET


def test_budget_exceeded_is_preserved_as_over_budget_build() -> None:
    result = generate(make_standard_catalog(), request(budget_cents=279_999))

    assert len(result.configs) == 1
    config = result.configs[0]
    assert config.total is not None
    assert config.total.amount_cents == 280_000
    assert config.financial_status is FinancialStatus.OVER_BUDGET
    assert result.rejected == ()


def test_zero_budget_does_not_disable_the_budget_check() -> None:
    result = generate(make_standard_catalog(), request(budget_cents=0))

    assert len(result.configs) == 1
    assert result.configs[0].financial_status is FinancialStatus.OVER_BUDGET


def test_missing_price_makes_total_unknown_not_zero() -> None:
    result = generate(make_standard_catalog(prices={}), request())

    assert len(result.configs) == 1
    config = result.configs[0]
    assert config.total is None
    assert config.financial_status is FinancialStatus.INDETERMINATE
    assert config.compatibility is CompatStatus.CONFIRMED
    assert config.known_subtotal.amount_cents == 0
    assert set(config.missing_price_component_ids) == {
        "cpu1",
        "mb1",
        "ram1",
        "st1",
        "psu1",
        "cooler1",
        "case1",
    }


def test_partial_prices_make_total_unknown_not_partial_sum() -> None:
    catalog = make_standard_catalog(
        prices={"cpu1": 100_000, "mb1": 80_000, "ram1": 30_000, "st1": 20_000}
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.total is None
    assert config.financial_status is FinancialStatus.INDETERMINATE
    assert config.known_subtotal.amount_cents == 230_000
    assert set(config.missing_price_component_ids) == {"psu1", "cooler1", "case1"}


def test_different_currency_is_not_converted_or_counted_as_zero() -> None:
    catalog = make_standard_catalog(
        prices={"cpu1": 100_000, "mb1": 80_000, "ram1": 30_000, "st1": 20_000},
        extra_prices=[make_price("psu1", 25_000, currency=Currency.USD)],
    )

    result = generate(catalog, request(currency=Currency.BRL))

    config = result.configs[0]
    assert config.total is None
    assert config.financial_status is FinancialStatus.INDETERMINATE
    assert config.currency is Currency.BRL
    assert config.known_subtotal.amount_cents == 230_000
    assert set(config.missing_price_component_ids) == {"psu1", "cooler1", "case1"}
    assert "psu1" in config.incomparable_price_component_ids


def test_prices_in_another_currency_do_not_fill_a_missing_requested_currency() -> None:
    catalog = make_standard_catalog(price_currency=Currency.USD)

    result = generate(catalog, request(currency=Currency.BRL))

    assert result.configs[0].total is None
    assert result.configs[0].financial_status is FinancialStatus.INDETERMINATE


def test_first_matching_price_record_is_used_deterministically() -> None:
    catalog = make_standard_catalog(extra_prices=[make_price("cpu1", 1)])

    result = generate(catalog, request())

    assert result.configs[0].total is not None
    assert result.configs[0].total.amount_cents == 280_000


def test_cpu_motherboard_socket_incompatibility_rejects_build() -> None:
    catalog = make_standard_catalog(cpu_socket="AM4", mb_socket="AM5")

    result = generate(catalog, request())

    assert result.configs == ()
    assert len(result.rejected) == 1
    assert result.rejected[0].reason == "incompatible"
    assert result.rejected[0].detail == "socket mismatch"


def test_cpu_motherboard_platform_incompatibility_rejects_build() -> None:
    catalog = make_standard_catalog(
        cpu_socket=None,
        mb_socket=None,
        cpu_platform=Platform.AMD_AM4,
        mb_platform=Platform.AMD_AM5,
    )

    result = generate(catalog, request())

    assert result.configs == ()
    assert result.rejected[0].detail == "platform mismatch"


def test_ram_incompatibility_rejects_build() -> None:
    catalog = make_standard_catalog(ram_specs={"ram_type": "DDR4", "power_draw_watts": "10"})

    result = generate(catalog, request())

    assert result.configs == ()
    assert result.rejected[0].reason == "incompatible"
    assert result.rejected[0].detail == "memory type mismatch"


def test_psu_insufficiency_rejects_build_when_power_data_exists() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "500", "integrated_graphics": "yes"},
        mb_specs={"ram_type": "DDR5", "ram_slots": "4", "power_draw_watts": "50"},
        ram_specs={"ram_type": "DDR5", "power_draw_watts": "30"},
        storage_specs={"power_draw_watts": "20"},
        psu_specs={"wattage": "500"},
        cooler_specs={"socket": "AM5", "cooling_capacity_watts": "600"},
    )

    result = generate(catalog, request())

    assert result.configs == ()
    assert result.rejected[0].reason == "psu_insufficient"
    assert "below the required" in (result.rejected[0].detail or "")


def test_psu_meeting_estimate_plus_safety_margin_is_adequate_by_model() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "500", "integrated_graphics": "yes"},
        mb_specs={
            "ram_type": "DDR5",
            "ram_slots": "4",
            "power_draw_watts": "50",
            "form_factor": "ATX",
        },
        ram_specs={"ram_type": "DDR5", "power_draw_watts": "30"},
        storage_specs={"power_draw_watts": "20"},
        psu_specs={"wattage": "800"},
        cooler_specs={"socket": "AM5"},
        case_specs={"form_factor": "ATX"},
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.compatibility is CompatStatus.CONFIRMED
    assert config.psu_adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert config.psu_adequacy is not PsuAdequacy.CONFIRMED
    assert config.psu_assessment.subtotal_watts == 610  # +10 for cooler/case
    assert config.psu_assessment.required_watts == 793
    assert config.recommendation_status is RecommendationStatus.RECOMMENDED


def test_unknown_compatibility_is_not_reported_as_confirmed() -> None:
    catalog = make_standard_catalog(
        cpu_socket=None,
        mb_socket=None,
        cpu_platform=Platform.UNKNOWN,
        mb_platform=Platform.UNKNOWN,
    )

    result = generate(catalog, request())

    assert len(result.configs) == 1
    config = result.configs[0]
    assert config.compatibility is CompatStatus.UNKNOWN
    assert "insufficient data for socket/platform" in config.compatibility_notes
    assert config.financial_status is FinancialStatus.WITHIN_BUDGET
    assert result.rejected == ()


def test_unknown_ram_data_is_not_reported_as_confirmed() -> None:
    catalog = make_standard_catalog(ram_specs={"power_draw_watts": "10"})

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.compatibility is CompatStatus.UNKNOWN
    assert config.compatibility_notes == ("insufficient data for ram type",)


def test_missing_cpu_power_keeps_compatibility_but_keeps_psu_unknown() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"integrated_graphics": "yes"},
        mb_specs={"ram_type": "DDR5", "ram_slots": "4"},
        ram_specs={"ram_type": "DDR5"},
        storage_specs={},
        psu_specs={"wattage": "650"},
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.compatibility is CompatStatus.CONFIRMED
    assert config.compatibility_notes == ()
    assert config.psu_adequacy is PsuAdequacy.UNKNOWN
    assert config.power_missing_component_ids == ("cpu1",)
    assert config.recommendation_status is RecommendationStatus.REVIEW
    assert result.rejected == ()


def test_missing_motherboard_ram_and_storage_power_does_not_block_recommendation() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"tdp_watts": "85", "integrated_graphics": "yes"},
        mb_specs={"ram_type": "DDR5", "ram_slots": "4"},
        ram_specs={"ram_type": "DDR5"},
        storage_specs={},
        psu_specs={"wattage": "500"},
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.compatibility is CompatStatus.CONFIRMED
    assert config.psu_adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert config.power_missing_component_ids == ()
    assert config.psu_assessment.required_watts == 176
    assert config.recommendation_status is RecommendationStatus.RECOMMENDED


def test_spec_conflict_is_a_review_reason_even_when_everything_else_passes() -> None:
    conflicting_motherboard = make_component(
        "mb1",
        ComponentType.MOTHERBOARD,
        socket="AM5",
        platform=Platform.AMD_AM5,
        specs={"ram_type": "DDR5", "ram_slots": "4", "power_draw_watts": "50"},
        spec_conflicts=("dois valores documentados para o formato",),
    )
    base = make_standard_catalog()
    catalog = Catalog(
        components=tuple(
            conflicting_motherboard if component.id == "mb1" else component
            for component in base.components
        ),
        prices=base.prices,
        max_price_age_days=36_500,
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.spec_conflict_component_ids == ("mb1",)
    assert config.recommendation_status is RecommendationStatus.REVIEW


def test_foreign_currency_price_is_reviewed_as_incomparable() -> None:
    catalog = make_standard_catalog(
        prices={
            "cpu1": 100_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "cooler1": 10_000,
            "case1": 15_000,
        },
        extra_prices=[make_price("psu1", 25_000, currency=Currency.USD)],
    )

    result = generate(catalog, request(currency=Currency.BRL))

    config = result.configs[0]
    assert config.total is None
    assert config.missing_price_component_ids == ("psu1",)
    assert config.incomparable_price_component_ids == ("psu1",)
    assert config.recommendation_status is RecommendationStatus.REVIEW


def test_missing_required_component_returns_specific_rejection() -> None:
    base = make_standard_catalog()
    remaining_ids = {
        component.id
        for component in base.components
        if component.component_type is not ComponentType.PSU
    }
    catalog = Catalog(
        components=tuple(
            component for component in base.components if component.id in remaining_ids
        ),
        prices=tuple(price for price in base.prices if price.component_id in remaining_ids),
    )

    result = generate(catalog, request())

    assert result.configs == ()
    assert result.rejected[0].reason == "missing_required"
    assert result.rejected[0].detail == "psu"


def test_empty_catalog_has_no_possible_build() -> None:
    result = generate(Catalog.empty(), request())

    assert result.configs == ()
    assert result.rejected[0].reason == "missing_required"
    assert result.rejected[0].detail == "cpu"


def test_ranking_orders_by_price_then_id_across_full_result() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component(
                "cpu2",
                ComponentType.CPU,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"power_draw_watts": "120", "integrated_graphics": "yes"},
            ),
            make_component("st2", ComponentType.STORAGE, specs={"power_draw_watts": "10"}),
        ],
        prices={
            "cpu1": 100_000,
            "cpu2": 50_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "st2": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
        },
    )

    result = generate(catalog, request())

    assert [config.id for config in result.configs] == [
        "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
        "cpu2|mb1|ram1|st2|cooler1|case1|psu1",
        "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
        "cpu1|mb1|ram1|st2|cooler1|case1|psu1",
    ]
    assert [config.total.amount_cents for config in result.configs if config.total] == [
        230_000,
        230_000,
        280_000,
        280_000,
    ]


def test_prefer_lower_price_false_preserves_legacy_tie_break_order() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component("st2", ComponentType.STORAGE, specs={"power_draw_watts": "10"}),
        ],
        prices={
            "cpu1": 100_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "st2": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
        },
    )

    result = generate(catalog, request(prefer_lower_price=False))

    assert [config.id for config in result.configs] == [
        "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
        "cpu1|mb1|ram1|st2|cooler1|case1|psu1",
    ]


def test_search_limit_is_reported_and_stops_generation() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component(
                "cpu2",
                ComponentType.CPU,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"power_draw_watts": "120", "integrated_graphics": "no"},
            ),
            make_component(
                "mb2",
                ComponentType.MOTHERBOARD,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"ram_type": "DDR5", "ram_slots": "4", "power_draw_watts": "50"},
            ),
        ],
        include_gpu=True,
        prices={
            "cpu1": 100_000,
            "cpu2": 100_000,
            "mb1": 80_000,
            "mb2": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
            "gpu1": 15_000,
        },
    )

    result = generate(catalog, request(), max_combos=2)

    assert result.limit_reached is True
    assert len(result.configs) == 2


def test_zero_max_combos_means_unlimited() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component(
                "cpu2",
                ComponentType.CPU,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"power_draw_watts": "120", "integrated_graphics": "no"},
            ),
            make_component(
                "mb2",
                ComponentType.MOTHERBOARD,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"ram_type": "DDR5", "ram_slots": "4", "power_draw_watts": "50"},
            ),
        ],
        include_gpu=True,
        prices={
            "cpu1": 100_000,
            "cpu2": 100_000,
            "mb1": 80_000,
            "mb2": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
            "gpu1": 15_000,
        },
    )

    result = generate(catalog, request(), max_combos=0)

    assert result.limit_reached is False
    assert len(result.configs) == 4
    gpu_builds = [config for config in result.configs if config.cpu.id == "cpu2"]
    assert len(gpu_builds) == 2
    assert all(config.gpu is not None and config.gpu.id == "gpu1" for config in gpu_builds)
    assert all(config.gpu is None for config in result.configs if config.cpu.id == "cpu1")


def test_must_use_existing_is_rejected_explicitly() -> None:
    with pytest.raises(UnsupportedMountOptionError, match="must_use_existing"):
        generate(make_standard_catalog(), request(must_use_existing=("cpu1",)))


def test_optional_components_use_first_candidate_and_are_priced() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"power_draw_watts": "120", "integrated_graphics": "no"},
        extra_components=[
            make_component(
                "gpu1",
                ComponentType.GPU,
                specs={"power_draw_watts": "150", "interface": "PCIe 3.0 x16"},
            ),
            make_component(
                "gpu2",
                ComponentType.GPU,
                specs={"power_draw_watts": "200", "interface": "PCIe 3.0 x16"},
            ),
            make_component(
                "cooler_alt",
                ComponentType.COOLER,
                socket="AM5",
                specs={"socket": "AM5", "power_draw_watts": "5"},
            ),
            make_component(
                "case_alt",
                ComponentType.CASE,
                specs={"form_factor": "ATX", "power_draw_watts": "10"},
            ),
        ],
        extra_prices=[
            make_price("gpu1", 200_000),
            make_price("gpu2", 999_999),
            make_price("cooler_alt", 15_000),
            make_price("case_alt", 20_000),
        ],
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.gpu is not None and config.gpu.id == "gpu1"
    assert config.cooler is not None and config.cooler.id == "cooler1"  # first in our default order
    assert config.case is not None and config.case.id == "case1"
    assert config.total is not None
    assert config.compatibility is CompatStatus.CONFIRMED


def test_generation_is_deterministic() -> None:
    catalog = make_standard_catalog()

    first = generate(catalog, request())
    second = generate(catalog, request())

    assert first == second


def test_large_exact_monetary_values_are_preserved() -> None:
    catalog = make_standard_catalog(
        prices={
            "cpu1": 900_000_000_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
        }
    )

    result = generate(catalog, request(budget_cents=1_000_000_000_000))

    assert result.configs[0].total is not None
    assert result.configs[0].total.amount_cents == 900_000_180_000


def test_generator_rejects_invalid_combo_limit() -> None:
    with pytest.raises(ValueError):
        generate(make_standard_catalog(), request(), max_combos=-1)
    with pytest.raises(TypeError):
        generate(make_standard_catalog(), request(), max_combos=True)  # type: ignore[arg-type]


def test_mount_request_rejects_string_must_use_existing() -> None:
    with pytest.raises(TypeError, match="sequence of ids"):
        MountRequest(budget_cents=1000, must_use_existing="cpu1")  # type: ignore[arg-type]


def test_stale_prices_are_exposed_without_changing_the_known_total() -> None:
    base = make_standard_catalog()
    catalog = Catalog(
        components=base.components,
        prices=base.prices,
        updated_at="2024-03-01T00:00:00Z",
        max_price_age_days=30,
    )

    result = generate(catalog, request())

    config = result.configs[0]
    assert config.total is not None
    assert config.total.amount_cents == 280_000
    assert config.known_subtotal.amount_cents == 280_000
    assert set(config.stale_price_component_ids) == {
        "cpu1",
        "mb1",
        "ram1",
        "st1",
        "psu1",
        "cooler1",
        "case1",
    }
