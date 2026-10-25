from __future__ import annotations

from datetime import UTC, datetime

from fastapi.testclient import TestClient

from app.api.factory import create_app
from app.catalog.loaders import DEFAULT_CATALOG_PATH, load_catalog
from app.domain.enums import CatalogState, ComponentType, Currency

EXPECTED_COUNTS = {
    ComponentType.CPU: 3,
    ComponentType.MOTHERBOARD: 8,
    ComponentType.RAM: 7,
    ComponentType.STORAGE: 8,
    ComponentType.PSU: 6,
}
EXPECTED_COMBINATIONS = 3 * 8 * 7 * 8 * 6


def _recommend(client: TestClient, budget_cents: int, query: str = ""):
    response = client.post(
        f"/api/v1/mount/recommend{query}",
        json={"budget_cents": budget_cents, "currency": "BRL"},
    )
    assert response.status_code == 200
    return response.json()


def test_shipped_catalog_is_valid_and_references_only_existing_components() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)

    assert catalog.state is CatalogState.LOADED
    assert catalog.format_version == 1
    assert catalog.updated_at is not None
    assert len(catalog.components) == 32
    assert len(catalog.prices) == 32
    assert len({component.id for component in catalog.components}) == len(catalog.components)
    assert all(price.currency is Currency.BRL for price in catalog.prices)
    assert all(price.url and price.url.startswith("https://") for price in catalog.prices)
    assert all(price.affiliate is False for price in catalog.prices)
    assert all(price.price_cents > 0 for price in catalog.prices)
    assert all(price.in_stock is True for price in catalog.prices)
    assert all(price.source for price in catalog.prices)
    assert all(price.last_updated_iso8601 for price in catalog.prices)
    assert all(catalog.component_by_id(price.component_id) is not None for price in catalog.prices)

    counts = {
        component_type: len(catalog.components_of_type(component_type))
        for component_type in ComponentType
    }
    required_counts = {component_type: counts[component_type] for component_type in EXPECTED_COUNTS}
    assert required_counts == EXPECTED_COUNTS
    assert {price.store for price in catalog.prices} == {"KaBuM!", "Amazon Brasil"}


def test_catalog_endpoint_uses_the_shipped_catalog() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    with TestClient(create_app(catalog)) as client:
        response = client.get("/api/v1/catalog/components")

    assert response.status_code == 200
    body = response.json()
    assert len(body["components"]) == 32
    assert body["catalog"]["state"] == "loaded"
    assert body["catalog"]["component_count"] == 32
    assert body["catalog"]["price_count"] == 32
    assert body["catalog"]["format_version"] == 1
    assert body["catalog"]["updated_at"] == catalog.updated_at
    assert body["explanation"] is None
    assert any(component["spec_conflicts"] for component in body["components"])


def test_shipped_catalog_has_no_recommendation_at_1000_but_paginates_review_candidates() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    with TestClient(create_app(catalog)) as client:
        body = _recommend(client, 100_000)

    assert body["configs"] == []
    assert body["configs_pagination"] == {
        "page": 1,
        "page_size": 20,
        "total": 0,
        "total_pages": 0,
        "has_next": False,
        "next_page": None,
    }
    assert len(body["review_candidates"]) == 20
    assert body["review_candidates_pagination"] == {
        "page": 1,
        "page_size": 20,
        "total": EXPECTED_COMBINATIONS,
        "total_pages": 404,
        "has_next": True,
        "next_page": 2,
    }

    explanation = body["explanation"]
    assert "review_candidates" in explanation
    assert "over_budget=8064" in explanation
    assert "spec_conflict=2016" in explanation
    assert "compatibility_unknown=1728" in explanation

    for candidate in body["review_candidates"]:
        assert candidate["recommendation_status"] == "review"
        assert candidate["financial_status"] == "over_budget"
        assert candidate["psu_adequacy"] == "confirmed"
        assert candidate["missing_price_component_ids"] == []
        assert candidate["stale_price_component_ids"] == []
        assert candidate["incomparable_price_component_ids"] == []

    reason_codes = {
        reason["code"]
        for candidate in body["review_candidates"]
        for reason in candidate["review_reasons"]
    }
    assert reason_codes <= {"over_budget", "spec_conflict", "compatibility_unknown"}
    assert "over_budget" in reason_codes


def test_shipped_catalog_recommends_real_configs_at_2000_and_3000() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    with TestClient(create_app(catalog)) as client:
        two_thousand = _recommend(client, 200_000)
        three_thousand = _recommend(client, 300_000)

    assert two_thousand["configs_pagination"]["total"] == 331
    assert two_thousand["configs_pagination"]["total_pages"] == 17
    assert two_thousand["configs_pagination"]["has_next"] is True
    assert len(two_thousand["configs"]) == 20
    assert two_thousand["configs"][0]["total_price_cents"] == 160_421
    assert two_thousand["review_candidates_pagination"]["total"] == 7_733
    assert two_thousand["review_candidates_pagination"]["total_pages"] == 387
    assert len(two_thousand["review_candidates"]) == 20
    assert two_thousand["explanation"] is None

    assert three_thousand["configs_pagination"]["total"] == 4_116
    assert three_thousand["configs_pagination"]["total_pages"] == 206
    assert len(three_thousand["configs"]) == 20
    assert three_thousand["configs"][0]["total_price_cents"] == 160_421
    assert three_thousand["review_candidates_pagination"]["total"] == 3_948
    assert three_thousand["review_candidates_pagination"]["total_pages"] == 198
    assert len(three_thousand["review_candidates"]) == 20
    assert three_thousand["explanation"] is None

    for budget_cents, configs in (
        (200_000, two_thousand["configs"]),
        (300_000, three_thousand["configs"]),
    ):
        for config in configs:
            assert config["recommendation_status"] == "recommended"
            assert config["compatibility"] == "confirmed"
            assert config["psu_adequacy"] == "confirmed"
            assert config["psu_assessment"]["method"] == "psu-v1"
            assert config["psu_assessment"]["code"] == "psu_wattage_sufficient"
            assert config["financial_status"] == "within_budget"
            assert config["missing_price_component_ids"] == []
            assert config["stale_price_component_ids"] == []
            assert config["incomparable_price_component_ids"] == []
            assert config["spec_conflict_component_ids"] == []
            assert config["total_price_cents"] <= budget_cents


def test_real_catalog_review_pagination_is_independent_and_bounded() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    with TestClient(create_app(catalog)) as client:
        first = _recommend(client, 100_000, "?review_page=1&review_page_size=100")
        second = _recommend(client, 100_000, "?review_page=2&review_page_size=100")
        configs_page_two = _recommend(client, 300_000, "?config_page=2&config_page_size=100")
        invalid = client.post(
            "/api/v1/mount/recommend?review_page_size=101",
            json={"budget_cents": 100_000, "currency": "BRL"},
        )
        invalid_config_size = client.post(
            "/api/v1/mount/recommend?config_page_size=101",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert len(first["review_candidates"]) == 100
    assert first["review_candidates_pagination"]["total_pages"] == 81
    assert len(second["review_candidates"]) == 100
    assert second["review_candidates_pagination"] == {
        "page": 2,
        "page_size": 100,
        "total": EXPECTED_COMBINATIONS,
        "total_pages": 81,
        "has_next": True,
        "next_page": 3,
    }
    first_ids = {candidate["id"] for candidate in first["review_candidates"]}
    second_ids = {candidate["id"] for candidate in second["review_candidates"]}
    assert first_ids.isdisjoint(second_ids)

    assert len(configs_page_two["configs"]) == 100
    assert configs_page_two["configs_pagination"] == {
        "page": 2,
        "page_size": 100,
        "total": 4_116,
        "total_pages": 42,
        "has_next": True,
        "next_page": 3,
    }
    assert configs_page_two["review_candidates_pagination"]["page"] == 1

    assert invalid.status_code == 422
    assert invalid.json()["error_code"] == "VALIDATION_ERROR"
    assert invalid_config_size.status_code == 422
    assert invalid_config_size.json()["error_code"] == "VALIDATION_ERROR"


def test_shipped_catalog_prices_are_fresh_at_observation_time() -> None:
    catalog = load_catalog(DEFAULT_CATALOG_PATH)
    assert catalog.updated_at is not None
    observed_at = datetime.fromisoformat(catalog.updated_at.replace("Z", "+00:00"))
    assert observed_at.tzinfo is not None

    for price in catalog.prices:
        assert catalog.is_price_stale(price, now=observed_at.astimezone(UTC)) is False
