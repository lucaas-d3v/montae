from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime, timedelta

from app.domain.component import Component
from app.domain.enums import CatalogState, ComponentType, Currency
from app.domain.price import PriceRecord


def _parse_aware_datetime(value: str, field_name: str) -> datetime:
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{field_name} must be a non-empty ISO 8601 string")
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as exc:
        raise ValueError(f"{field_name} must be a valid ISO 8601 datetime") from exc
    if parsed.tzinfo is None or parsed.utcoffset() is None:
        raise ValueError(f"{field_name} must include a timezone offset")
    return parsed.astimezone(UTC)


@dataclass(frozen=True, slots=True)
class Catalog:
    """In-memory component and price catalog.

    The catalog has no HTTP dependency and no persistence. Price selection is
    deterministic: the first record for the component in the requested
    currency wins. Records in other currencies are never converted or summed.
    """

    components: tuple[Component, ...] = ()
    prices: tuple[PriceRecord, ...] = ()
    format_version: int | None = None
    updated_at: str | None = None
    state: CatalogState = CatalogState.LOADED
    explanation: str | None = None
    max_price_age_days: int = 30

    def __post_init__(self) -> None:
        if not isinstance(self.components, tuple):
            object.__setattr__(self, "components", tuple(self.components))
        if not isinstance(self.prices, tuple):
            object.__setattr__(self, "prices", tuple(self.prices))
        object.__setattr__(self, "state", CatalogState(self.state))

        if self.format_version is not None:
            if isinstance(self.format_version, bool) or not isinstance(self.format_version, int):
                raise TypeError("catalog format_version must be an integer or None")
            if self.format_version < 1:
                raise ValueError("catalog format_version must be positive")
        if self.updated_at is not None:
            _parse_aware_datetime(self.updated_at, "catalog updated_at")
        if self.explanation is not None and not isinstance(self.explanation, str):
            raise TypeError("catalog explanation must be a string or None")
        if isinstance(self.max_price_age_days, bool) or not isinstance(
            self.max_price_age_days, int
        ):
            raise TypeError("catalog max_price_age_days must be an integer")
        if self.max_price_age_days < 0:
            raise ValueError("catalog max_price_age_days must not be negative")

        if self.state == CatalogState.UNAVAILABLE and self.components:
            raise ValueError("an unavailable catalog must not contain components")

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
            if price.component_id not in seen_ids:
                raise ValueError(
                    f"catalog price references unknown component: {price.component_id}"
                )

        # A catalog built directly without a state should describe its contents
        # rather than claiming a non-empty load. Loaders set the state explicitly
        # for empty and unavailable files.
        if not self.components and self.state == CatalogState.LOADED:
            object.__setattr__(self, "state", CatalogState.EMPTY)
        elif self.components and self.state == CatalogState.EMPTY:
            object.__setattr__(self, "state", CatalogState.LOADED)

    @classmethod
    def empty(cls, explanation: str | None = None) -> Catalog:
        return cls(
            state=CatalogState.EMPTY,
            explanation=explanation or "Nenhum componente foi carregado no catálogo.",
        )

    @classmethod
    def unavailable(cls, explanation: str) -> Catalog:
        return cls(state=CatalogState.UNAVAILABLE, explanation=explanation)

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

    def has_price_in_other_currency(self, component_id: str, currency: Currency) -> bool:
        """Whether a component has a price only outside the requested currency.

        Such a price is not converted and does not count towards the total, but
        it is surfaced separately from a completely missing price.
        """

        if self.price_for(component_id, currency) is not None:
            return False
        return any(
            record.component_id == component_id and record.currency != currency
            for record in self.prices
        )

    def is_price_stale(
        self,
        price: PriceRecord,
        *,
        now: datetime | None = None,
    ) -> bool:
        """Whether a price is older than the catalog freshness window.

        Freshness is measured against the current time by default, not against
        the catalog's own ``updated_at`` field: an old catalog must not make its
        old prices look fresh. ``now`` is injectable so tests stay deterministic.

        Invalid timestamps are treated as not evaluable rather than as stale;
        loaders reject invalid timestamps before a catalog reaches the engine.
        """

        reference = now or datetime.now(UTC)
        if reference.tzinfo is None or reference.utcoffset() is None:
            raise ValueError("staleness reference time must include a timezone")
        try:
            observed = _parse_aware_datetime(
                price.last_updated_iso8601, "price last_updated_iso8601"
            )
        except ValueError:
            return False
        return reference.astimezone(UTC) - observed > timedelta(days=self.max_price_age_days)
