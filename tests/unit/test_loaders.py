from __future__ import annotations

import json
from pathlib import Path

import pytest

from app.catalog.loaders import (
    CatalogLoadError,
    load_catalog,
    load_catalog_or_empty,
)
from app.domain.enums import CatalogState, Currency, Platform


def valid_payload() -> dict[str, object]:
    return {
        "format_version": 1,
        "updated_at": "2026-10-25T16:00:00Z",
        "components": [
            {
                "id": "cpu1",
                "component_type": "cpu",
                "name": "CPU de teste",
                "brand": "Fabricante",
                "platform": "intel_xeon_lga2011_3",
                "socket": "LGA2011-3",
                "specs": {"tdp_watts": "105"},
                "notes": "nota",
            }
        ],
        "prices": [
            {
                "component_id": "cpu1",
                "store": "Loja de teste",
                "price_cents": 123_456,
                "currency": "BRL",
                "url": "https://example.test/produto/cpu1",
                "affiliate_url": "https://example.test/afiliado/cpu1",
                "in_stock": True,
                "observed_at": "2026-10-25T16:00:00Z",
                "source": "página de teste",
                "note": "preço regular",
            }
        ],
    }


def write_catalog(tmp_path: Path, payload: object) -> Path:
    path = tmp_path / "catalog.json"
    path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
    return path


def test_load_catalog_parses_valid_file(tmp_path: Path) -> None:
    path = write_catalog(tmp_path, valid_payload())

    catalog = load_catalog(path)

    assert catalog.state is CatalogState.LOADED
    assert catalog.format_version == 1
    assert catalog.updated_at == "2026-10-25T16:00:00Z"
    assert len(catalog.components) == 1
    assert len(catalog.prices) == 1
    component = catalog.components[0]
    assert component.id == "cpu1"
    assert component.platform is Platform.INTEL_XEON_LGA2011_3
    assert dict(component.specs) == {"tdp_watts": "105"}
    price = catalog.prices[0]
    assert price.component_id == "cpu1"
    assert price.price_cents == 123_456
    assert price.currency is Currency.BRL
    assert price.affiliate is True
    assert price.affiliate_url == "https://example.test/afiliado/cpu1"
    assert price.note == "preço regular"


def test_empty_valid_catalog_is_loaded_as_empty(tmp_path: Path) -> None:
    path = write_catalog(
        tmp_path,
        {
            "format_version": 1,
            "updated_at": "2026-10-25T16:00:00Z",
            "components": [],
            "prices": [],
        },
    )

    catalog = load_catalog(path)

    assert catalog.state is CatalogState.EMPTY
    assert catalog.components == ()
    assert catalog.prices == ()
    assert catalog.explanation


def test_missing_file_is_reported_without_substituting_fake_data(tmp_path: Path) -> None:
    missing = tmp_path / "missing.json"

    with pytest.raises(FileNotFoundError):
        load_catalog(missing)

    catalog = load_catalog_or_empty(missing)
    assert catalog.state is CatalogState.UNAVAILABLE
    assert catalog.components == ()
    assert str(missing) in (catalog.explanation or "")


def test_malformed_json_is_not_silently_discarded(tmp_path: Path) -> None:
    path = tmp_path / "catalog.json"
    path.write_text("{", encoding="utf-8")

    with pytest.raises(CatalogLoadError, match="invalid JSON"):
        load_catalog(path)
    with pytest.raises(CatalogLoadError, match="invalid JSON"):
        load_catalog_or_empty(path)


def test_duplicate_component_id_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    components = payload["components"]
    assert isinstance(components, list)
    components.append(dict(components[0]))
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="duplicates component id"):
        load_catalog(path)


def test_price_referencing_unknown_component_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    prices = payload["prices"]
    assert isinstance(prices, list)
    prices[0]["component_id"] = "missing"
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="references unknown component"):
        load_catalog(path)


def test_float_price_cents_are_rejected_instead_of_rounded(tmp_path: Path) -> None:
    payload = valid_payload()
    prices = payload["prices"]
    assert isinstance(prices, list)
    prices[0]["price_cents"] = 123_456.7
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="integer number of cents"):
        load_catalog(path)


def test_unknown_keys_are_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    components = payload["components"]
    assert isinstance(components, list)
    components[0]["unexpected"] = "value"
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="unknown key"):
        load_catalog(path)


def test_unsupported_format_version_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    payload["format_version"] = 2
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="unsupported catalog format_version"):
        load_catalog(path)


def test_timestamp_without_timezone_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    payload["updated_at"] = "2026-10-25T16:00:00"
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="timezone"):
        load_catalog(path)


def test_non_http_product_url_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    prices = payload["prices"]
    assert isinstance(prices, list)
    prices[0]["url"] = "ftp://example.test/produto"
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="absolute http"):
        load_catalog(path)


def test_non_string_spec_value_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    components = payload["components"]
    assert isinstance(components, list)
    components[0]["specs"] = {"tdp_watts": 105}
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="must be a string"):
        load_catalog(path)


def test_affiliate_url_equal_to_listing_url_is_rejected(tmp_path: Path) -> None:
    payload = valid_payload()
    prices = payload["prices"]
    assert isinstance(prices, list)
    prices[0]["affiliate_url"] = prices[0]["url"]
    path = write_catalog(tmp_path, payload)

    with pytest.raises(CatalogLoadError, match="distinct affiliate link"):
        load_catalog(path)
