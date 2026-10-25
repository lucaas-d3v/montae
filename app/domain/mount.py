from __future__ import annotations

from dataclasses import dataclass

from app.domain.enums import Currency


@dataclass(frozen=True, slots=True)
class MountRequest:
    budget_cents: int
    currency: Currency = Currency.BRL
    must_use_existing: tuple[str, ...] = ()
    prefer_lower_price: bool = True

    def __post_init__(self) -> None:
        if isinstance(self.budget_cents, bool) or not isinstance(self.budget_cents, int):
            raise TypeError("budget_cents must be an integer")
        if self.budget_cents < 0:
            raise ValueError("budget_cents must not be negative")
        object.__setattr__(self, "currency", Currency(self.currency))
        if not isinstance(self.must_use_existing, tuple):
            if isinstance(self.must_use_existing, str):
                raise TypeError("must_use_existing must be a sequence of ids, not a string")
            object.__setattr__(self, "must_use_existing", tuple(self.must_use_existing))
        for component_id in self.must_use_existing:
            if not isinstance(component_id, str) or not component_id.strip():
                raise ValueError("must_use_existing ids must be non-empty strings")
        if not isinstance(self.prefer_lower_price, bool):
            raise TypeError("prefer_lower_price must be a boolean")
