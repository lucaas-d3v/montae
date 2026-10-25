from __future__ import annotations

from types import MappingProxyType

import pytest

from app.catalog.catalog import Catalog
from app.domain.compat import CompatResult
from app.domain.component import Component
from app.domain.enums import CompatStatus, ComponentType, Currency, Platform
from app.domain.price import Money, PriceRecord, PriceSnapshot
from tests.helpers import make_catalog, make_component, make_price


def test_component_types_match_legacy_domain() -> None:
    assert {component_type.value for component_type in ComponentType} == {
        "cpu",
        "motherboard",
        "ram",
        "storage",
        "gpu",
        "psu",
        "cooler",
        "case",
        "other",
    }


def test_platform_values_match_legacy_domain() -> None:
    assert Platform.AMD_AM5.value == "amd_am5"
    assert Platform.INTEL_XEON_LGA2011_3.value == "intel_xeon_lga2011_3"
    assert Platform.UNKNOWN.value == "unknown"


def test_compatibility_status_has_three_values() -> None:
    assert {status.value for status in CompatStatus} == {
        "confirmed",
        "unknown",
        "incompatible",
    }


def test_component_normalizes_specs_and_exposes_read_only_mapping() -> None:
    component = make_component(
        "cpu1",
        ComponentType.CPU,
        socket="AM5",
        platform=Platform.AMD_AM5,
        specs={"tdp_watts": "120"},
    )

    assert component.component_type is ComponentType.CPU
    assert component.platform is Platform.AMD_AM5
    assert isinstance(component.specs, MappingProxyType)
    assert component.specs == {"tdp_watts": "120"}
    with pytest.raises(TypeError):
        component.specs["tdp_watts"] = "999"  # type: ignore[index]


@pytest.mark.parametrize("component_id", ["", "   "])
def test_component_rejects_blank_id(component_id: str) -> None:
    with pytest.raises(ValueError):
        make_component(component_id, ComponentType.CPU)


def test_component_rejects_blank_name() -> None:
    with pytest.raises(ValueError):
        Component(
            id="cpu1",
            component_type=ComponentType.CPU,
            name=" ",
        )


def test_component_rejects_blank_socket() -> None:
    with pytest.raises(ValueError):
        make_component("cpu1", ComponentType.CPU, socket=" ")


def test_component_rejects_non_string_spec_value() -> None:
    with pytest.raises(TypeError):
        Component(
            id="cpu1",
            component_type=ComponentType.CPU,
            name="cpu1",
            specs={"tdp_watts": 120},  # type: ignore[dict-item]
        )


def test_money_uses_exact_integer_cents_and_same_currency() -> None:
    total = Money(100_000, Currency.BRL) + Money(25_000, Currency.BRL)

    assert total == Money(125_000, Currency.BRL)
    assert total.amount_cents == 125_000


def test_money_rejects_mixed_currency_addition() -> None:
    with pytest.raises(ValueError, match="different currencies"):
        _ = Money(100, Currency.BRL) + Money(100, Currency.USD)


@pytest.mark.parametrize("amount", [-1, -100_000])
def test_money_rejects_negative_amounts(amount: int) -> None:
    with pytest.raises(ValueError):
        Money(amount)


def test_money_rejects_boolean_amount() -> None:
    with pytest.raises(TypeError):
        Money(True)  # type: ignore[arg-type]


def test_money_rejects_float_amount() -> None:
    with pytest.raises(TypeError):
        Money(10.5)  # type: ignore[arg-type]


def test_price_record_requires_provenance_and_valid_cents() -> None:
    record = make_price("cpu1", 123_456)

    assert record.price_cents == 123_456
    assert record.currency is Currency.BRL
    assert record.last_updated_iso8601 == "2024-01-01T00:00:00Z"
    assert record.source == "teste"

    with pytest.raises(ValueError):
        PriceRecord(
            component_id="cpu1",
            store="",
            price_cents=1,
            last_updated_iso8601="2024-01-01T00:00:00Z",
            source="teste",
        )
    with pytest.raises(ValueError):
        make_price("cpu1", -1)


def test_price_snapshot_rejects_foreign_component_records() -> None:
    with pytest.raises(ValueError, match="does not match"):
        PriceSnapshot("cpu1", (make_price("ram1", 100),))


def test_catalog_queries_components_and_first_matching_price() -> None:
    cpu = make_component("cpu1", ComponentType.CPU)
    ram = make_component("ram1", ComponentType.RAM)
    catalog = make_catalog(
        [cpu, ram],
        [
            make_price("cpu1", 100_000),
            make_price("cpu1", 50_000),
            make_price("cpu1", 99_999, currency=Currency.USD),
        ],
    )

    assert catalog.components_of_type(ComponentType.CPU) == (cpu,)
    assert catalog.component_by_id("ram1") is ram
    assert catalog.component_by_id("missing") is None
    assert catalog.price_for("cpu1", Currency.BRL).price_cents == 100_000  # type: ignore[union-attr]
    assert catalog.price_for("cpu1", Currency.EUR) is None


def test_catalog_rejects_duplicate_component_ids() -> None:
    with pytest.raises(ValueError, match="duplicate component id"):
        Catalog(
            components=(
                make_component("cpu1", ComponentType.CPU),
                make_component("cpu1", ComponentType.CPU),
            )
        )


def test_compat_result_coerces_status() -> None:
    result = CompatResult("confirmed", "socket match")

    assert result.status is CompatStatus.CONFIRMED
    assert result.reason == "socket match"
