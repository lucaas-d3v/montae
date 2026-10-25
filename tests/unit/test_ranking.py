from __future__ import annotations

import pytest

from app.domain.enums import ComponentType, Currency, FinancialStatus, Platform
from app.domain.mount import MountRequest
from app.mounting.generator import generate
from app.mounting.ranking import rank_configs, score_by_price
from tests.helpers import make_component, make_standard_catalog


def test_score_by_price_prefers_lower_totals_and_honors_zero_weight() -> None:
    cheap = score_by_price(100_000, 1.0)
    expensive = score_by_price(500_000, 1.0)

    assert cheap > expensive
    assert score_by_price(100_000, 0.0) == 0.0
    assert score_by_price(100_000, -1.0) == 0.0


def test_unknown_total_is_ranked_after_known_total() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component(
                "cpu2",
                ComponentType.CPU,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"power_draw_watts": "120", "integrated_graphics": "yes"},
            )
        ],
        prices={
            "cpu1": 100_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
        },
    )

    result = generate(catalog, MountRequest(budget_cents=1_000_000))

    assert [config.id for config in result.configs] == [
        "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
        "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
    ]
    assert result.configs[0].total is not None
    assert result.configs[1].total is None
    assert result.configs[1].financial_status is FinancialStatus.INDETERMINATE


def test_unknown_compatibility_is_ranked_after_confirmed_even_if_cheaper() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component(
                "cpu2",
                ComponentType.CPU,
                specs={"power_draw_watts": "120", "integrated_graphics": "yes"},
            )
        ],
        prices={
            "cpu1": 100_000,
            "cpu2": 50_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
        },
    )

    result = generate(catalog, MountRequest(budget_cents=1_000_000))

    assert [config.id for config in result.configs] == [
        "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
        "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
    ]
    assert result.configs[0].total is not None
    assert result.configs[0].total.amount_cents == 280_000
    assert result.configs[1].total is not None
    assert result.configs[1].total.amount_cents == 230_000
    assert result.configs[0].compatibility.value == "confirmed"
    assert result.configs[1].compatibility.value == "unknown"


def test_over_budget_is_ranked_before_financially_indeterminate() -> None:
    catalog = make_standard_catalog(
        extra_components=[
            make_component(
                "cpu2",
                ComponentType.CPU,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"power_draw_watts": "120", "integrated_graphics": "yes"},
            )
        ],
        prices={
            "cpu1": 100_000,
            "mb1": 80_000,
            "ram1": 30_000,
            "st1": 20_000,
            "psu1": 25_000,
            "cooler1": 10_000,
            "case1": 15_000,
        },
    )

    result = generate(catalog, MountRequest(budget_cents=100_000))

    assert [config.id for config in result.configs] == [
        "cpu1|mb1|ram1|st1|cooler1|case1|psu1",
        "cpu2|mb1|ram1|st1|cooler1|case1|psu1",
    ]
    assert result.configs[0].financial_status is FinancialStatus.OVER_BUDGET
    assert result.configs[1].financial_status is FinancialStatus.INDETERMINATE


def test_ranking_is_deterministic_when_reapplied() -> None:
    result = generate(make_standard_catalog(), MountRequest(budget_cents=1_000_000))

    first = rank_configs(result.configs)
    second = rank_configs(result.configs)

    assert first == second
    assert tuple(config.id for config in first) == tuple(config.id for config in second)


def test_ranking_refuses_to_compare_prices_in_different_currencies() -> None:
    brl_config = generate(
        make_standard_catalog(),
        MountRequest(budget_cents=1_000_000, currency=Currency.BRL),
    ).configs[0]
    usd_config = generate(
        make_standard_catalog(price_currency=Currency.USD),
        MountRequest(budget_cents=1_000_000, currency=Currency.USD),
    ).configs[0]

    with pytest.raises(ValueError, match="different currencies"):
        rank_configs((brl_config, usd_config))
