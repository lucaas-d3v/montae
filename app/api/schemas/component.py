from __future__ import annotations

from pydantic import BaseModel

from app.catalog.catalog import Catalog
from app.domain.component import Component
from app.domain.enums import CatalogState, ComponentType, Platform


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

    @classmethod
    def from_domain(cls, component: Component) -> ComponentOut:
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
