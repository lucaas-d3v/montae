from __future__ import annotations

from dataclasses import dataclass

from app.domain.enums import Currency


def _require_non_negative_cents(value: int, field_name: str) -> None:
    if isinstance(value, bool) or not isinstance(value, int):
        raise TypeError(f"{field_name} must be an integer number of cents")
    if value < 0:
        raise ValueError(f"{field_name} must not be negative")


def _require_optional_string(value: str | None, field_name: str) -> None:
    if value is not None and not isinstance(value, str):
        raise TypeError(f"price {field_name} must be a string or None")


@dataclass(frozen=True, slots=True)
class Money:
    """Exact monetary value.

    Prices are stored as integer cents. Floats are never used as the primary
    representation of money, and values in different currencies cannot be
    added together.
    """

    amount_cents: int
    currency: Currency = Currency.BRL

    def __post_init__(self) -> None:
        _require_non_negative_cents(self.amount_cents, "amount_cents")
        object.__setattr__(self, "currency", Currency(self.currency))

    def __add__(self, other: object) -> Money:
        if not isinstance(other, Money):
            return NotImplemented
        if self.currency != other.currency:
            raise ValueError("cannot add money values in different currencies")
        return Money(self.amount_cents + other.amount_cents, self.currency)


@dataclass(frozen=True, slots=True)
class PriceRecord:
    component_id: str
    store: str
    price_cents: int
    last_updated_iso8601: str
    source: str
    currency: Currency = Currency.BRL
    url: str | None = None
    affiliate_url: str | None = None
    in_stock: bool | None = None
    shipping_available: bool | None = None
    shipping_note: str | None = None
    note: str | None = None

    def __post_init__(self) -> None:
        _require_non_negative_cents(self.price_cents, "price_cents")
        object.__setattr__(self, "currency", Currency(self.currency))

        for field_name in ("component_id", "store", "last_updated_iso8601", "source"):
            value = getattr(self, field_name)
            if not isinstance(value, str) or not value.strip():
                raise ValueError(f"price {field_name} must be a non-empty string")

        for field_name in ("url", "affiliate_url", "shipping_note", "note"):
            _require_optional_string(getattr(self, field_name), field_name)

        for field_name in ("in_stock", "shipping_available"):
            value = getattr(self, field_name)
            if not isinstance(value, bool) and value is not None:
                raise TypeError(f"price {field_name} must be a boolean or None")

        if self.affiliate_url is not None and self.affiliate_url == self.url:
            raise ValueError("affiliate_url must be a distinct affiliate link, not the listing url")

    @property
    def affiliate(self) -> bool:
        """Whether a genuine affiliate link is recorded.

        The flag is derived from ``affiliate_url`` so the two can never
        disagree. A listing URL alone never marks a record as affiliate.
        """

        return self.affiliate_url is not None


@dataclass(frozen=True, slots=True)
class PriceSnapshot:
    component_id: str
    records: tuple[PriceRecord, ...] = ()

    def __post_init__(self) -> None:
        if not isinstance(self.component_id, str) or not self.component_id.strip():
            raise ValueError("snapshot component_id must be a non-empty string")
        if not isinstance(self.records, tuple):
            object.__setattr__(self, "records", tuple(self.records))
        for record in self.records:
            if not isinstance(record, PriceRecord):
                raise TypeError("snapshot records must be PriceRecord instances")
            if record.component_id != self.component_id:
                raise ValueError("snapshot record component_id does not match snapshot")
