from __future__ import annotations

from dataclasses import dataclass

from app.domain.component import Component
from app.domain.enums import ComponentType, Currency
from app.domain.price import PriceRecord


@dataclass(frozen=True, slots=True)
class Catalog:
    """In-memory component and price catalog.

    The catalog has no HTTP dependency and no persistence. Price selection is
    deterministic: the first record for the component in the requested
    currency wins. Records in other currencies are never converted or summed.
    """

    components: tuple[Component, ...] = ()
    prices: tuple[PriceRecord, ...] = ()

    def __post_init__(self) -> None:
        if not isinstance(self.components, tuple):
            object.__setattr__(self, "components", tuple(self.components))
        if not isinstance(self.prices, tuple):
            object.__setattr__(self, "prices", tuple(self.prices))

        seen_ids: set[str] = set()
        for component in self.components:
            if not isinstance(component, Component):
                raise TypeError("catalog components must be Component instances")
            if component.id in seen_ids:
                raise ValueError(f"duplicate component id in catalog: {component.id}")
            seen_ids.add(component.id)

        for price in self.prices:
            if not isinstance(price, PriceRecord):
                raise TypeError("catalog prices must be PriceRecord instances")

    @classmethod
    def empty(cls) -> Catalog:
        return cls()

    def components_of_type(self, component_type: ComponentType) -> tuple[Component, ...]:
        return tuple(c for c in self.components if c.component_type == component_type)

    def component_by_id(self, component_id: str) -> Component | None:
        for component in self.components:
            if component.id == component_id:
                return component
        return None

    def price_for(self, component_id: str, currency: Currency) -> PriceRecord | None:
        for record in self.prices:
            if record.component_id == component_id and record.currency == currency:
                return record
        return None
