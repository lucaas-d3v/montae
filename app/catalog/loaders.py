from __future__ import annotations

import json
from datetime import date, datetime
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

from app.catalog.catalog import Catalog
from app.domain.component import Component
from app.domain.enums import CatalogState, ComponentType, Currency, Platform
from app.domain.price import PriceRecord

SUPPORTED_FORMAT_VERSION = 1
DEFAULT_CATALOG_PATH = Path(__file__).resolve().parents[2] / "data" / "catalog.json"

_COMPONENT_KEYS = {
    "id",
    "component_type",
    "name",
    "brand",
    "platform",
    "socket",
    "specs",
    "notes",
    "spec_conflicts",
    "image_url",
    "image_source_url",
    "image_verified_at",
}
_PRICE_KEYS = {
    "component_id",
    "store",
    "price_cents",
    "currency",
    "url",
    "affiliate_url",
    "in_stock",
    "shipping_available",
    "shipping_note",
    "observed_at",
    "source",
    "note",
}


class CatalogLoadError(ValueError):
    """Raised when a catalog file exists but cannot be trusted."""


def _context(path: Path, field: str) -> str:
    return f"{path}: {field}"


def _require_mapping(value: object, context: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise CatalogLoadError(f"{context} must be an object")
    return value


def _reject_unknown_keys(data: dict[str, Any], allowed: set[str], context: str) -> None:
    unknown = sorted(set(data) - allowed)
    if unknown:
        raise CatalogLoadError(f"{context} has unknown key(s): {', '.join(unknown)}")


def _require_string(data: dict[str, Any], key: str, context: str) -> str:
    if key not in data:
        raise CatalogLoadError(f"{context}.{key} is required")
    value = data[key]
    if not isinstance(value, str) or not value.strip():
        raise CatalogLoadError(f"{context}.{key} must be a non-empty string")
    return value


def _optional_string(data: dict[str, Any], key: str, context: str) -> str | None:
    if key not in data or data[key] is None:
        return None
    value = data[key]
    if not isinstance(value, str):
        raise CatalogLoadError(f"{context}.{key} must be a string or null")
    if not value.strip():
        raise CatalogLoadError(f"{context}.{key} must not be blank; omit it when unknown")
    return value


def _optional_bool(data: dict[str, Any], key: str, context: str) -> bool | None:
    if key not in data or data[key] is None:
        return None
    value = data[key]
    if not isinstance(value, bool):
        raise CatalogLoadError(f"{context}.{key} must be a boolean or null")
    return value


def _optional_date(data: dict[str, Any], key: str, context: str) -> str | None:
    value = _optional_string(data, key, context)
    if value is None:
        return None
    try:
        parsed = date.fromisoformat(value)
    except ValueError as exc:
        raise CatalogLoadError(f"{context}.{key} must be an ISO 8601 date (YYYY-MM-DD)") from exc
    if parsed.isoformat() != value:
        raise CatalogLoadError(f"{context}.{key} must be an ISO 8601 date (YYYY-MM-DD)")
    return value


def _parse_datetime(value: str, context: str) -> None:
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as exc:
        raise CatalogLoadError(f"{context} must be a valid ISO 8601 datetime") from exc
    if parsed.tzinfo is None or parsed.utcoffset() is None:
        raise CatalogLoadError(f"{context} must include a timezone offset")


def _validate_url(value: str | None, context: str) -> None:
    if value is None:
        return
    parsed = urlparse(value)
    if parsed.scheme not in {"http", "https"} or not parsed.netloc:
        raise CatalogLoadError(f"{context} must be an absolute http(s) URL")


def _validate_image_url(value: str | None, context: str) -> None:
    if value is None:
        return
    parsed = urlparse(value)
    is_remote = parsed.scheme in {"http", "https"} and bool(parsed.netloc)
    is_local_path = not parsed.scheme and value.startswith("/")
    if not is_remote and not is_local_path:
        raise CatalogLoadError(f"{context} must be an absolute http(s) URL or a project path")


def _parse_components(raw_components: object, path: Path) -> tuple[Component, ...]:
    context = _context(path, "components")
    if not isinstance(raw_components, list):
        raise CatalogLoadError(f"{context} must be an array")

    components: list[Component] = []
    seen_ids: set[str] = set()
    for index, raw in enumerate(raw_components):
        item_context = f"{context}[{index}]"
        data = _require_mapping(raw, item_context)
        _reject_unknown_keys(data, _COMPONENT_KEYS, item_context)

        component_id = _require_string(data, "id", item_context)
        if component_id in seen_ids:
            raise CatalogLoadError(f"{item_context}.id duplicates component id {component_id!r}")
        seen_ids.add(component_id)

        component_type = _require_string(data, "component_type", item_context)
        try:
            ComponentType(component_type)
        except ValueError as exc:
            allowed = ", ".join(item.value for item in ComponentType)
            raise CatalogLoadError(
                f"{item_context}.component_type must be one of: {allowed}"
            ) from exc

        name = _require_string(data, "name", item_context)
        brand = _optional_string(data, "brand", item_context)
        socket = _optional_string(data, "socket", item_context)
        notes = _optional_string(data, "notes", item_context)
        platform_value = data.get("platform", Platform.UNKNOWN.value)
        if not isinstance(platform_value, str):
            raise CatalogLoadError(f"{item_context}.platform must be a string")
        try:
            platform = Platform(platform_value)
        except ValueError as exc:
            allowed = ", ".join(item.value for item in Platform)
            raise CatalogLoadError(f"{item_context}.platform must be one of: {allowed}") from exc

        raw_specs = data.get("specs", {})
        if not isinstance(raw_specs, dict):
            raise CatalogLoadError(f"{item_context}.specs must be an object")
        specs: dict[str, str] = {}
        for key, value in raw_specs.items():
            if not isinstance(key, str) or not key.strip():
                raise CatalogLoadError(f"{item_context}.specs keys must be non-empty strings")
            if not isinstance(value, str):
                raise CatalogLoadError(f"{item_context}.specs[{key!r}] must be a string")
            specs[key] = value

        raw_conflicts = data.get("spec_conflicts", [])
        if not isinstance(raw_conflicts, list):
            raise CatalogLoadError(f"{item_context}.spec_conflicts must be an array")
        spec_conflicts: list[str] = []
        for conflict_index, conflict in enumerate(raw_conflicts):
            if not isinstance(conflict, str) or not conflict.strip():
                raise CatalogLoadError(
                    f"{item_context}.spec_conflicts[{conflict_index}] must be a non-empty string"
                )
            spec_conflicts.append(conflict)

        image_url = _optional_string(data, "image_url", item_context)
        if image_url is not None:
            _validate_image_url(image_url, f"{item_context}.image_url")
        image_source_url = _optional_string(data, "image_source_url", item_context)
        if image_source_url is not None:
            _validate_url(image_source_url, f"{item_context}.image_source_url")
        image_verified_at = _optional_date(data, "image_verified_at", item_context)

        try:
            components.append(
                Component(
                    id=component_id,
                    component_type=ComponentType(component_type),
                    name=name,
                    brand=brand,
                    platform=platform,
                    socket=socket,
                    specs=specs,
                    notes=notes,
                    spec_conflicts=tuple(spec_conflicts),
                    image_url=image_url,
                    image_source_url=image_source_url,
                    image_verified_at=image_verified_at,
                )
            )
        except (TypeError, ValueError) as exc:
            raise CatalogLoadError(f"{item_context} is invalid: {exc}") from exc

    return tuple(components)


def _parse_prices(
    raw_prices: object,
    components: tuple[Component, ...],
    path: Path,
) -> tuple[PriceRecord, ...]:
    context = _context(path, "prices")
    if not isinstance(raw_prices, list):
        raise CatalogLoadError(f"{context} must be an array")

    known_ids = {component.id for component in components}
    prices: list[PriceRecord] = []
    for index, raw in enumerate(raw_prices):
        item_context = f"{context}[{index}]"
        data = _require_mapping(raw, item_context)
        _reject_unknown_keys(data, _PRICE_KEYS, item_context)

        component_id = _require_string(data, "component_id", item_context)
        if component_id not in known_ids:
            raise CatalogLoadError(
                f"{item_context}.component_id references unknown component {component_id!r}"
            )

        store = _require_string(data, "store", item_context)
        source = _require_string(data, "source", item_context)
        observed_at = _require_string(data, "observed_at", item_context)
        _parse_datetime(observed_at, f"{item_context}.observed_at")

        if "price_cents" not in data:
            raise CatalogLoadError(f"{item_context}.price_cents is required")
        price_cents = data["price_cents"]
        if isinstance(price_cents, bool) or not isinstance(price_cents, int):
            raise CatalogLoadError(f"{item_context}.price_cents must be an integer number of cents")
        if price_cents < 0:
            raise CatalogLoadError(f"{item_context}.price_cents must not be negative")

        currency = _require_string(data, "currency", item_context)
        try:
            Currency(currency)
        except ValueError as exc:
            allowed = ", ".join(item.value for item in Currency)
            raise CatalogLoadError(f"{item_context}.currency must be one of: {allowed}") from exc

        url = _optional_string(data, "url", item_context)
        affiliate_url = _optional_string(data, "affiliate_url", item_context)
        _validate_url(url, f"{item_context}.url")
        _validate_url(affiliate_url, f"{item_context}.affiliate_url")

        in_stock = _optional_bool(data, "in_stock", item_context)
        shipping_available = _optional_bool(data, "shipping_available", item_context)
        shipping_note = _optional_string(data, "shipping_note", item_context)
        note = _optional_string(data, "note", item_context)

        try:
            prices.append(
                PriceRecord(
                    component_id=component_id,
                    store=store,
                    price_cents=price_cents,
                    currency=Currency(currency),
                    last_updated_iso8601=observed_at,
                    source=source,
                    url=url,
                    affiliate_url=affiliate_url,
                    in_stock=in_stock,
                    shipping_available=shipping_available,
                    shipping_note=shipping_note,
                    note=note,
                )
            )
        except (TypeError, ValueError) as exc:
            raise CatalogLoadError(f"{item_context} is invalid: {exc}") from exc

    return tuple(prices)


def load_catalog(path: str | Path | None = None) -> Catalog:
    """Load and strictly validate a versioned local catalog file.

    A missing file is reported as ``FileNotFoundError`` so callers can choose
    between a hard failure and an explicitly empty catalog. A file that exists
    but is malformed, contains duplicate ids, or references unknown components
    raises :class:`CatalogLoadError`; problems are never silently discarded.
    """

    catalog_path = Path(path) if path is not None else DEFAULT_CATALOG_PATH
    try:
        text = catalog_path.read_text(encoding="utf-8")
    except FileNotFoundError:
        raise
    except OSError as exc:
        raise CatalogLoadError(f"cannot read catalog {catalog_path}: {exc}") from exc
    except UnicodeDecodeError as exc:
        raise CatalogLoadError(f"catalog {catalog_path} is not valid UTF-8") from exc

    try:
        payload = json.loads(text)
    except json.JSONDecodeError as exc:
        raise CatalogLoadError(
            f"invalid JSON in {catalog_path} at line {exc.lineno}, column {exc.colno}: {exc.msg}"
        ) from exc

    data = _require_mapping(payload, str(catalog_path))
    _reject_unknown_keys(
        data, {"format_version", "updated_at", "components", "prices"}, str(catalog_path)
    )

    if "format_version" not in data:
        raise CatalogLoadError(f"{catalog_path}: format_version is required")
    format_version = data["format_version"]
    if isinstance(format_version, bool) or not isinstance(format_version, int):
        raise CatalogLoadError(f"{catalog_path}: format_version must be an integer")
    if format_version != SUPPORTED_FORMAT_VERSION:
        raise CatalogLoadError(
            f"{catalog_path}: unsupported catalog format_version {format_version}; "
            f"supported version is {SUPPORTED_FORMAT_VERSION}"
        )

    updated_at = _require_string(data, "updated_at", str(catalog_path))
    _parse_datetime(updated_at, f"{catalog_path}: updated_at")
    if "components" not in data:
        raise CatalogLoadError(f"{catalog_path}: components is required")
    if "prices" not in data:
        raise CatalogLoadError(f"{catalog_path}: prices is required")

    components = _parse_components(data["components"], catalog_path)
    prices = _parse_prices(data["prices"], components, catalog_path)
    if not components and prices:
        raise CatalogLoadError(f"{catalog_path}: prices cannot exist without components")

    state = CatalogState.LOADED if components else CatalogState.EMPTY
    explanation = (
        None if components else "O catálogo foi carregado, mas não contém componentes nem preços."
    )
    try:
        return Catalog(
            components=components,
            prices=prices,
            format_version=format_version,
            updated_at=updated_at,
            state=state,
            explanation=explanation,
        )
    except (TypeError, ValueError) as exc:
        raise CatalogLoadError(f"{catalog_path} is invalid: {exc}") from exc


def load_catalog_or_empty(path: str | Path | None = None) -> Catalog:
    """Load a catalog, converting a missing file into an explicit empty state.

    Any existing but invalid file still raises :class:`CatalogLoadError`; empty
    data is never substituted for corrupt data.
    """

    try:
        return load_catalog(path)
    except FileNotFoundError:
        catalog_path = Path(path) if path is not None else DEFAULT_CATALOG_PATH
        return Catalog.unavailable(f"Arquivo de catálogo não encontrado em {catalog_path}.")
