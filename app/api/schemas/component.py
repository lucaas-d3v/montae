from __future__ import annotations

from pydantic import BaseModel

from app.catalog.catalog import Catalog
from app.domain.component import Component
from app.domain.enums import CatalogState, ComponentType, Currency, Platform


class PriceOut(BaseModel):
    component_id: str
    store: str
    price_cents: int
    currency: Currency
    last_updated_iso8601: str
    source: str
    url: str | None = None
    in_stock: bool | None = None
    note: str | None = None


class ComponentOut(BaseModel):
    id: str
    component_type: ComponentType
    name: str
    brand: str | None
    platform: Platform
    socket: str | None
    specs: dict[str, str]
    notes: str | None
    spec_conflicts: list[str]
    image_url: str | None = None
    image_source_url: str | None = None
    image_verified_at: str | None = None
    price_cents: int | None = None
    price_currency: Currency | None = None
    price_store: str | None = None
    price_source: str | None = None
    price_url: str | None = None
    price_updated_at: str | None = None
    price_in_stock: bool | None = None
    price_note: str | None = None
    prices: list[PriceOut] = []

    @classmethod
    def from_domain(cls, component: Component, catalog: Catalog | None = None) -> ComponentOut:
        prices_list: list[PriceOut] = []
        price_cents = None
        price_currency = None
        price_store = None
        price_source = None
        price_url = None
        price_updated_at = None
        price_in_stock = None
        price_note = None
        if catalog is not None:
            # get all prices for this component
            for pr in catalog.prices:
                if pr.component_id == component.id:
                    prices_list.append(
                        PriceOut(
                            component_id=pr.component_id,
                            store=pr.store,
                            price_cents=pr.price_cents,
                            currency=pr.currency,
                            last_updated_iso8601=pr.last_updated_iso8601,
                            source=pr.source,
                            url=pr.url,
                            in_stock=pr.in_stock,
                            note=pr.note,
                        )
                    )
            # pick BRL first as per convention
            brl = catalog.price_for(component.id, Currency.BRL)
            if brl is None and prices_list:
                # fallback to first price
                brl = next((p for p in catalog.prices if p.component_id == component.id), None)
            if brl is not None:
                price_cents = brl.price_cents
                price_currency = brl.currency
                price_store = brl.store
                price_source = brl.source
                price_url = brl.url
                price_updated_at = brl.last_updated_iso8601
                price_in_stock = brl.in_stock
                price_note = brl.note
        return cls(
            id=component.id,
            component_type=component.component_type,
            name=component.name,
            brand=component.brand,
            platform=component.platform,
            socket=component.socket,
            specs=dict(component.specs),
            notes=component.notes,
            spec_conflicts=list(component.spec_conflicts),
            image_url=component.image_url,
            image_source_url=component.image_source_url,
            image_verified_at=component.image_verified_at,
            price_cents=price_cents,
            price_currency=price_currency,
            price_store=price_store,
            price_source=price_source,
            price_url=price_url,
            price_updated_at=price_updated_at,
            price_in_stock=price_in_stock,
            price_note=price_note,
            prices=prices_list,
        )


class CatalogInfoOut(BaseModel):
    state: CatalogState
    format_version: int | None
    updated_at: str | None
    component_count: int
    price_count: int
    max_price_age_days: int
    explanation: str | None

    @classmethod
    def from_domain(cls, catalog: Catalog) -> CatalogInfoOut:
        return cls(
            state=catalog.state,
            format_version=catalog.format_version,
            updated_at=catalog.updated_at,
            component_count=len(catalog.components),
            price_count=len(catalog.prices),
            max_price_age_days=catalog.max_price_age_days,
            explanation=catalog.explanation,
        )


class CatalogResponse(BaseModel):
    components: list[ComponentOut]
    catalog: CatalogInfoOut
    explanation: str | None = None
