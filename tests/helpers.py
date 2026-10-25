"""Shared test builders.

All data here is synthetic test data; it is not part of the application
catalog and is never exposed by the default app.
"""

from __future__ import annotations

from collections.abc import Iterable, Mapping

from app.catalog.catalog import Catalog
from app.domain.component import Component
from app.domain.enums import ComponentType, Currency, Platform
from app.domain.price import PriceRecord

DEFAULT_PRICES: dict[str, int] = {
    "cpu1": 100_000,
    "mb1": 80_000,
    "ram1": 30_000,
    "st1": 20_000,
    "psu1": 25_000,
}


def make_component(
    component_id: str,
    component_type: ComponentType,
    *,
    socket: str | None = None,
    platform: Platform = Platform.UNKNOWN,
    specs: Mapping[str, str] | None = None,
    name: str | None = None,
    brand: str | None = None,
    notes: str | None = None,
    spec_conflicts: tuple[str, ...] = (),
) -> Component:
    return Component(
        id=component_id,
        component_type=component_type,
        name=name or component_id,
        brand=brand,
        platform=platform,
        socket=socket,
        specs=specs or {},
        notes=notes,
        spec_conflicts=spec_conflicts,
    )


def make_price(
    component_id: str,
    price_cents: int,
    *,
    currency: Currency = Currency.BRL,
    store: str = "loja-teste",
    source: str = "teste",
    in_stock: bool | None = True,
) -> PriceRecord:
    return PriceRecord(
        component_id=component_id,
        store=store,
        price_cents=price_cents,
        currency=currency,
        last_updated_iso8601="2024-01-01T00:00:00Z",
        source=source,
        in_stock=in_stock,
    )


def make_catalog(
    components: Iterable[Component],
    prices: Iterable[PriceRecord] = (),
    *,
    max_price_age_days: int = 36_500,
) -> Catalog:
    """Build a test catalog.

    The large default freshness window keeps synthetic 2024 fixtures fresh so
    tests can focus on their actual subject. Tests about staleness pass a short
    window explicitly.
    """

    return Catalog(
        components=tuple(components),
        prices=tuple(prices),
        max_price_age_days=max_price_age_days,
    )


def make_standard_catalog(
    *,
    cpu_socket: str | None = "AM5",
    mb_socket: str | None = "AM5",
    cpu_platform: Platform = Platform.AMD_AM5,
    mb_platform: Platform = Platform.AMD_AM5,
    cpu_specs: Mapping[str, str] | None = None,
    mb_specs: Mapping[str, str] | None = None,
    ram_specs: Mapping[str, str] | None = None,
    storage_specs: Mapping[str, str] | None = None,
    psu_specs: Mapping[str, str] | None = None,
    prices: Mapping[str, int] | None = None,
    price_currency: Currency = Currency.BRL,
    extra_components: Iterable[Component] = (),
    extra_prices: Iterable[PriceRecord] = (),
) -> Catalog:
    """Create a confirmed, fully specified build by default.

    ``prices=None`` means the default BRL prices. Pass ``prices={}`` to omit
    all prices, or a partial mapping to omit individual prices.
    """
    cpu_specs = {"power_draw_watts": "120"} if cpu_specs is None else cpu_specs
    mb_specs = (
        {"ram_type": "DDR5", "ram_slots": "4", "power_draw_watts": "50"}
        if mb_specs is None
        else mb_specs
    )
    ram_specs = {"ram_type": "DDR5", "power_draw_watts": "10"} if ram_specs is None else ram_specs
    storage_specs = {"power_draw_watts": "10"} if storage_specs is None else storage_specs
    psu_specs = {"wattage": "650"} if psu_specs is None else psu_specs
    price_map = dict(DEFAULT_PRICES if prices is None else prices)

    components = [
        make_component(
            "cpu1",
            ComponentType.CPU,
            socket=cpu_socket,
            platform=cpu_platform,
            specs=cpu_specs,
        ),
        make_component(
            "mb1",
            ComponentType.MOTHERBOARD,
            socket=mb_socket,
            platform=mb_platform,
            specs=mb_specs,
        ),
        make_component("ram1", ComponentType.RAM, specs=ram_specs),
        make_component("st1", ComponentType.STORAGE, specs=storage_specs),
        make_component("psu1", ComponentType.PSU, specs=psu_specs),
    ]
    components.extend(extra_components)

    prices_list = [
        make_price(component_id, cents, currency=price_currency)
        for component_id, cents in price_map.items()
    ]
    prices_list.extend(extra_prices)
    return make_catalog(components, prices_list)
