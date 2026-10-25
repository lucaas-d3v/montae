from __future__ import annotations

from datetime import UTC, datetime

from fastapi.testclient import TestClient

from app.api.factory import create_app
from app.catalog.loaders import DEFAULT_CATALOG_PATH, load_catalog
from app.domain.enums import CatalogState, ComponentType, Currency


def test_shipped_catalog_is_valid_and_references_only_existing_components() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)

    assert catalog.state is CatalogState.LOADED
    assert catalog.format_version == 1
    assert catalog.updated_at is not None
    assert len(catalog.components) == 18
    assert len(catalog.prices) == 18
    assert len({component.id for component in catalog.components}) == len(catalog.components)
    assert all(price.currency is Currency.BRL for price in catalog.prices)
    assert all(price.url and price.url.startswith("https://") for price in catalog.prices)
    assert all(price.affiliate is False for price in catalog.prices)
    assert all(price.price_cents > 0 for price in catalog.prices)
    assert all(price.in_stock is True for price in catalog.prices)
    assert all(catalog.component_by_id(price.component_id) is not None for price in catalog.prices)

    counts = {
        component_type: len(catalog.components_of_type(component_type))
        for component_type in ComponentType
    }
    assert counts[ComponentType.CPU] == 1
    assert counts[ComponentType.MOTHERBOARD] == 4
    assert counts[ComponentType.RAM] == 5
    assert counts[ComponentType.STORAGE] == 4
    assert counts[ComponentType.PSU] == 4


def test_catalog_endpoint_uses_the_shipped_catalog() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    with TestClient(create_app(catalog)) as client:
        response = client.get("/api/v1/catalog/components")

    assert response.status_code == 200
    body = response.json()
    assert len(body["components"]) == 18
    assert body["catalog"]["state"] == "loaded"
    assert body["catalog"]["component_count"] == 18
    assert body["catalog"]["price_count"] == 18
    assert body["catalog"]["format_version"] == 1
    assert body["catalog"]["updated_at"] == catalog.updated_at
    assert body["explanation"] is None


def test_shipped_catalog_generates_review_candidates_but_no_confirmed_recommendations() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    with TestClient(create_app(catalog)) as client:
        response = client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 1_000_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    expected_combinations = (
        len(catalog.components_of_type(ComponentType.CPU))
        * len(catalog.components_of_type(ComponentType.MOTHERBOARD))
        * len(catalog.components_of_type(ComponentType.RAM))
        * len(catalog.components_of_type(ComponentType.STORAGE))
        * len(catalog.components_of_type(ComponentType.PSU))
    )
    assert len(body["review_candidates"]) == expected_combinations
    assert "review_candidates" in body["explanation"]
    assert "Dados de consumo ausentes" in body["explanation"]

    for candidate in body["review_candidates"]:
        assert candidate["compatibility"] == "unknown"
        assert "compatibility_unknown" in {reason["code"] for reason in candidate["review_reasons"]}
        assert candidate["power_missing_component_ids"]
        assert candidate["missing_price_component_ids"] == []


def test_shipped_catalog_prices_are_fresh_at_observation_time() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    assert catalog.updated_at is not None
    observed_at = datetime.fromisoformat(catalog.updated_at.replace("Z", "+00:00"))
    assert observed_at.tzinfo is not None

    for price in catalog.prices:
        assert catalog.is_price_stale(price, now=observed_at.astimezone(UTC)) is False
