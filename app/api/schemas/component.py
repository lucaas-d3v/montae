from __future__ import annotations

from pydantic import BaseModel

from app.domain.component import Component
from app.domain.enums import ComponentType, Platform


class ComponentOut(BaseModel):
    id: str
    component_type: ComponentType
    name: str
    brand: str | None
    platform: Platform
    socket: str | None
    specs: dict[str, str]
    notes: str | None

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
        )


class CatalogResponse(BaseModel):
    components: list[ComponentOut]
