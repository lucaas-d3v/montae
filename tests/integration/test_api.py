from __future__ import annotations

from collections.abc import Iterator
from dataclasses import replace

import pytest
from fastapi.testclient import TestClient

from app.api.factory import create_app
from app.catalog.catalog import Catalog
from app.domain.enums import ComponentType, Currency, Platform
from tests.helpers import make_component, make_price, make_standard_catalog


@pytest.fixture
def client() -> Iterator[TestClient]:
    with TestClient(create_app(make_standard_catalog())) as test_client:
        yield test_client


@pytest.fixture
def default_client() -> Iterator[TestClient]:
    with TestClient(create_app()) as test_client:
        yield test_client


def assert_error_shape(body: dict[str, object], error_code: str) -> None:
    assert set(body) == {"error_code", "message", "details"}
    assert body["error_code"] == error_code
    assert isinstance(body["message"], str) and body["message"]
    assert body["details"] is None or isinstance(body["details"], str)


def test_health_endpoint(client: TestClient) -> None:
    response = client.get("/health")

    assert response.status_code == 200
    assert response.headers["content-type"].startswith("application/json")
    assert response.json() == {"status": "ok"}


def test_default_catalog_endpoint_is_empty(default_client: TestClient) -> None:
    response = default_client.get("/api/v1/catalog/components")

    assert response.status_code == 200
    body = response.json()
    assert body["components"] == []
    assert body["catalog"]["state"] == "empty"
    assert body["catalog"]["component_count"] == 0
    assert body["catalog"]["price_count"] == 0
    assert body["explanation"]


def test_catalog_endpoint_serializes_injected_components() -> None:
    catalog = Catalog(
        components=(
            make_component(
                "cpu1",
                ComponentType.CPU,
                socket="AM5",
                platform=Platform.AMD_AM5,
                specs={"tdp_watts": "120"},
                brand="Fabricante",
                notes="nota",
            ),
        )
    )
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.get("/api/v1/catalog/components")

    assert response.status_code == 200
    body = response.json()
    assert body["components"][0]["id"] == "cpu1"
    assert body["components"][0]["component_type"] == "cpu"
    assert body["components"][0]["brand"] == "Fabricante"
    assert body["components"][0]["platform"] == "amd_am5"
    assert body["components"][0]["socket"] == "AM5"
    assert body["components"][0]["specs"] == {"tdp_watts": "120"}
    assert body["components"][0]["notes"] == "nota"
    assert body["components"][0]["spec_conflicts"] == []
    assert body["components"][0]["image_url"] is None
    assert body["components"][0]["image_source_url"] is None
    assert body["components"][0]["image_verified_at"] is None
    assert body["catalog"]["state"] == "loaded"
    assert body["catalog"]["component_count"] == 1
    assert body["catalog"]["price_count"] == 0
    assert body["explanation"] is None


def test_recommend_returns_ranked_eligible_config(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        json={"budget_cents": 300_000, "currency": "BRL"},
    )

    assert response.status_code == 200
    body = response.json()
    assert body["explanation"] is None
    assert body["review_candidates"] == []
    assert len(body["configs"]) == 1
    config = body["configs"][0]
    assert config["id"] == "cpu1|mb1|ram1|st1|cooler1|case1|psu1"
    assert config["total_price_cents"] == 280_000
    assert config["currency"] == "BRL"
    assert config["compatibility"] == "confirmed"
    assert config["compatibility_notes"] == []
    assert config["psu_adequacy"] == "adequate_by_model"
    assert config["psu_assessment"]["adequacy"] == "adequate_by_model"
    assert config["psu_assessment"]["method"] == "psu-v1"
    assert config["recommendation_status"] == "recommended"
    assert config["financial_status"] == "within_budget"
    assert config["known_subtotal_cents"] == 280_000
    assert config["missing_price_component_ids"] == []
    assert config["stale_price_component_ids"] == []
    assert config["power_missing_component_ids"] == []
    assert config["incomparable_price_component_ids"] == []
    assert config["spec_conflict_component_ids"] == []
    assert [check["rule"] for check in config["compatibility_checks"]] == [
        "cpu_motherboard",
        "ram",
        "cooler",
        "case",
    ]
    assert config["gpu"] is None
    assert config["cooler"] is not None
    assert config["case"] is not None
    assert config["cpu"]["id"] == "cpu1"
    assert config["motherboard"]["id"] == "mb1"
    assert [component["id"] for component in config["ram"]] == ["ram1"]
    assert [component["id"] for component in config["storage"]] == ["st1"]
    assert config["psu"]["id"] == "psu1"
    assert isinstance(config["total_price_cents"], int)
    assert body["configs_pagination"] == {
        "page": 1,
        "page_size": 20,
        "total": 1,
        "total_pages": 1,
        "has_next": False,
        "next_page": None,
    }
    assert body["review_candidates_pagination"]["total"] == 0


def test_recommend_serializes_complete_gpu_cooler_and_case_build() -> None:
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
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 400_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert len(body["configs"]) == 1
    config = body["configs"][0]
    assert config["id"] == "cpu1|mb1|ram1|st1|gpu1|cooler1|case1|psu1"
    assert config["recommendation_status"] == "recommended"
    assert config["psu_adequacy"] == "adequate_by_model"
    assert config["psu_assessment"]["adequacy"] == "adequate_by_model"
    assert config["total_price_cents"] == 330_000
    assert config["known_subtotal_cents"] == 330_000
    assert config["gpu"]["id"] == "gpu1"
    assert config["cooler"]["id"] == "cooler1"
    assert config["case"]["id"] == "case1"
    serialized_ids = {
        config["cpu"]["id"],
        config["motherboard"]["id"],
        *(component["id"] for component in config["ram"]),
        *(component["id"] for component in config["storage"]),
        config["gpu"]["id"],
        config["cooler"]["id"],
        config["case"]["id"],
        config["psu"]["id"],
    }
    assert serialized_ids == set(config["id"].split("|"))
    assert [check["rule"] for check in config["compatibility_checks"]] == [
        "cpu_motherboard",
        "ram",
        "cooler",
        "case",
        "gpu",
    ]


def test_recommend_inclusive_budget_boundary(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        json={"budget_cents": 280_000, "currency": "BRL"},
    )

    assert response.status_code == 200
    assert response.json()["configs"][0]["financial_status"] == "within_budget"


def test_recommend_over_budget_returns_review_candidate(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        json={"budget_cents": 279_999, "currency": "BRL"},
    )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    assert len(body["review_candidates"]) == 1
    candidate = body["review_candidates"][0]
    assert candidate["financial_status"] == "over_budget"
    assert candidate["total_price_cents"] == 280_000
    assert candidate["recommendation_status"] == "review"
    assert candidate["psu_adequacy"] == "adequate_by_model"
    assert [reason["code"] for reason in candidate["review_reasons"]] == ["over_budget"]
    assert body["review_candidates_pagination"]["total"] == 1
    assert "over_budget=1" in body["explanation"]
    assert "279999" not in body["explanation"]


def test_recommend_missing_prices_reports_indeterminate_cost() -> None:
    with TestClient(create_app(make_standard_catalog(prices={}))) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    candidate = body["review_candidates"][0]
    assert candidate["financial_status"] == "indeterminate"
    assert candidate["total_price_cents"] is None
    assert candidate["known_subtotal_cents"] == 0
    assert set(candidate["missing_price_component_ids"]) == {
        "cpu1",
        "mb1",
        "ram1",
        "st1",
        "psu1",
        "cooler1",
        "case1",
    }
    codes = [reason["code"] for reason in candidate["review_reasons"]]
    assert "cost_indeterminate" in codes
    assert "custo indeterminado" not in body["explanation"].lower()
    assert "cost_indeterminate=1" in body["explanation"]


def test_recommend_unknown_compatibility_is_not_a_recommendation() -> None:
    catalog = make_standard_catalog(
        cpu_socket=None,
        mb_socket=None,
        cpu_platform=Platform.UNKNOWN,
        mb_platform=Platform.UNKNOWN,
    )
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    candidate = body["review_candidates"][0]
    assert candidate["compatibility"] == "unknown"
    reasons = candidate["review_reasons"]
    assert any(
        reason["code"] == "compatibility_unknown" and reason["rule"] == "cpu_motherboard"
        for reason in reasons
    )
    assert "compatibility_unknown" in body["explanation"]


@pytest.mark.parametrize(
    "payload",
    [
        {},
        {"budget_cents": -1},
        {"budget_cents": 1000, "currency": "GBP"},
        {"budget_cents": 1000, "unexpected": True},
        {"budget_cents": "abc"},
        {"budget_cents": "123"},
        {"budget_cents": True},
        {"budget_cents": 1000, "prefer_lower_price": "true"},
        {"budget_cents": 1000, "must_use_existing": [""]},
    ],
)
def test_recommend_invalid_input_returns_validation_error(
    client: TestClient,
    payload: dict[str, object],
) -> None:
    response = client.post("/api/v1/mount/recommend", json=payload)

    assert response.status_code == 422
    body = response.json()
    assert_error_shape(body, "VALIDATION_ERROR")
    assert body["details"]


def test_recommend_malformed_json_returns_validation_error(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        content="{",
        headers={"content-type": "application/json"},
    )

    assert response.status_code == 422
    assert_error_shape(response.json(), "VALIDATION_ERROR")


def test_recommend_must_use_existing_is_unsupported(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        json={"budget_cents": 300_000, "must_use_existing": ["cpu1"]},
    )

    assert response.status_code == 422
    body = response.json()
    assert_error_shape(body, "UNSUPPORTED_OPTION")
    assert "must_use_existing" in body["message"]


def test_recommend_empty_must_use_existing_list_is_accepted(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        json={"budget_cents": 300_000, "must_use_existing": []},
    )

    assert response.status_code == 200
    assert len(response.json()["configs"]) == 1


def test_compare_remains_not_implemented(client: TestClient) -> None:
    response = client.post("/api/v1/mount/compare", json={"config_ids": ["a", "b"]})

    assert response.status_code == 501
    body = response.json()
    assert_error_shape(body, "NOT_IMPLEMENTED")
    assert "persistência" in (body["details"] or "")


def test_compare_is_also_not_implemented_without_body(client: TestClient) -> None:
    response = client.post("/api/v1/mount/compare")

    assert response.status_code == 501
    assert response.json()["error_code"] == "NOT_IMPLEMENTED"


def test_unknown_route_returns_contract_error(default_client: TestClient) -> None:
    response = default_client.get("/naoexiste")

    assert response.status_code == 404
    body = response.json()
    assert_error_shape(body, "NOT_FOUND")
    assert body["details"] is None


def test_method_not_allowed_returns_contract_error_and_allow_header(
    default_client: TestClient,
) -> None:
    response = default_client.delete("/health")

    assert response.status_code == 405
    assert_error_shape(response.json(), "METHOD_NOT_ALLOWED")
    assert "GET" in response.headers["allow"]


def test_catalog_rejects_wrong_method(default_client: TestClient) -> None:
    response = default_client.post("/api/v1/catalog/components")

    assert response.status_code == 405
    assert_error_shape(response.json(), "METHOD_NOT_ALLOWED")


def test_openapi_and_interactive_docs_are_available(default_client: TestClient) -> None:
    openapi_response = default_client.get("/openapi.json")
    docs_response = default_client.get("/docs")

    assert openapi_response.status_code == 200
    paths = openapi_response.json()["paths"]
    assert "/health" in paths
    assert "/api/v1/catalog/components" in paths
    assert "/api/v1/mount/recommend" in paths
    assert "/api/v1/mount/compare" in paths
    assert docs_response.status_code == 200
    assert "text/html" in docs_response.headers["content-type"]


def test_currency_is_preserved_in_recommendation(client: TestClient) -> None:
    response = client.post(
        "/api/v1/mount/recommend",
        json={"budget_cents": 300_000, "currency": Currency.BRL.value},
    )

    assert response.status_code == 200
    assert response.json()["configs"][0]["currency"] == Currency.BRL.value


def test_catalog_with_foreign_currency_price_still_returns_components() -> None:
    catalog = make_standard_catalog(
        extra_prices=[make_price("psu1", 1, currency=Currency.USD)],
    )
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.get("/api/v1/catalog/components")

    assert response.status_code == 200
    ids = [component["id"] for component in response.json()["components"]]
    assert ids == ["cpu1", "mb1", "ram1", "st1", "psu1", "cooler1", "case1"]


def test_recommend_stale_prices_are_review_candidates_not_recommendations() -> None:
    base = make_standard_catalog()
    catalog = Catalog(
        components=base.components,
        prices=base.prices,
        updated_at="2024-03-01T00:00:00Z",
        max_price_age_days=30,
    )
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    candidate = body["review_candidates"][0]
    assert candidate["financial_status"] == "within_budget"
    assert candidate["compatibility"] == "confirmed"
    assert set(candidate["stale_price_component_ids"]) == {
        "cpu1",
        "mb1",
        "ram1",
        "st1",
        "psu1",
        "cooler1",
        "case1",
    }
    assert any(reason["code"] == "stale_price" for reason in candidate["review_reasons"])
    assert "stale_price=1" in body["explanation"]


def test_recommend_spec_conflict_is_review_candidate_not_recommendation() -> None:
    base = make_standard_catalog()
    components = tuple(
        replace(component, spec_conflicts=("Especificações divergem entre as fontes.",))
        if component.id == "mb1"
        else component
        for component in base.components
    )
    catalog = Catalog(components=components, prices=base.prices, max_price_age_days=36_500)
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    candidate = body["review_candidates"][0]
    assert candidate["compatibility"] == "confirmed"
    assert candidate["psu_adequacy"] == "adequate_by_model"
    assert candidate["financial_status"] == "within_budget"
    assert candidate["spec_conflict_component_ids"] == ["mb1"]
    assert [reason["code"] for reason in candidate["review_reasons"]] == ["spec_conflict"]
    assert candidate["review_reasons"][0]["component_ids"] == ["mb1"]
    assert "spec_conflict=1" in body["explanation"]


def test_recommend_foreign_currency_price_is_incomparable_not_converted() -> None:
    base = make_standard_catalog()
    prices = tuple(price for price in base.prices if price.component_id != "psu1")
    prices += (make_price("psu1", 10_000, currency=Currency.USD),)
    catalog = Catalog(components=base.components, prices=prices, max_price_age_days=36_500)
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    candidate = body["review_candidates"][0]
    assert candidate["compatibility"] == "confirmed"
    assert candidate["psu_adequacy"] == "adequate_by_model"
    assert candidate["financial_status"] == "indeterminate"
    assert candidate["total_price_cents"] is None
    assert candidate["missing_price_component_ids"] == ["psu1"]
    assert candidate["incomparable_price_component_ids"] == ["psu1"]
    assert [reason["code"] for reason in candidate["review_reasons"]] == [
        "cost_indeterminate",
        "incomparable_price",
    ]
    assert candidate["review_reasons"][1]["component_ids"] == ["psu1"]
    assert "nenhuma conversão foi feita" in candidate["review_reasons"][1]["message"]
    assert "cost_indeterminate=1" in body["explanation"]
    assert "incomparable_price=1" in body["explanation"]


def test_recommend_missing_power_data_names_the_components() -> None:
    catalog = make_standard_catalog(
        cpu_specs={"integrated_graphics": "yes"},
        mb_specs={"ram_type": "DDR5", "ram_slots": "4"},
        ram_specs={"ram_type": "DDR5"},
        storage_specs={},
        psu_specs={"wattage": "650"},
    )
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 200
    body = response.json()
    assert body["configs"] == []
    candidate = body["review_candidates"][0]
    assert candidate["compatibility"] == "confirmed"
    assert candidate["psu_adequacy"] == "unknown"
    assert candidate["power_missing_component_ids"] == ["cpu1"]
    psu_reason = next(
        reason for reason in candidate["review_reasons"] if reason["code"] == "psu_unknown"
    )
    assert psu_reason["component_ids"] == ["cpu1"]
    assert "Dados publicados de consumo ausentes" in psu_reason["message"]


def test_recommend_empty_catalog_returns_422_with_catalog_explanation() -> None:
    with TestClient(create_app()) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 422
    body = response.json()
    assert_error_shape(body, "NO_CONFIG_MATCH")
    assert "catálogo=empty" in body["details"]
    assert "Nenhum componente foi carregado" in body["details"]
    for psu_state in (
        "fonte adequada pelo modelo=0",
        "fonte confirmada=0",
        "fonte desconhecida=0",
        "fonte insuficiente=0",
    ):
        assert psu_state in body["details"]


def test_catalog_endpoint_reports_unavailable_state_without_crashing() -> None:
    catalog = Catalog.unavailable("Arquivo de catálogo ausente para o teste.")
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.get("/api/v1/catalog/components")

    assert response.status_code == 200
    body = response.json()
    assert body["components"] == []
    assert body["catalog"]["state"] == "unavailable"
    assert body["catalog"]["component_count"] == 0
    assert body["explanation"] == "Arquivo de catálogo ausente para o teste."


def test_recommend_without_required_component_returns_422() -> None:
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
        max_price_age_days=36_500,
    )
    with TestClient(create_app(catalog)) as test_client:
        response = test_client.post(
            "/api/v1/mount/recommend",
            json={"budget_cents": 300_000, "currency": "BRL"},
        )

    assert response.status_code == 422
    body = response.json()
    assert_error_shape(body, "NO_CONFIG_MATCH")
    assert "rejeições: missing_required:psu=1" in body["details"]
