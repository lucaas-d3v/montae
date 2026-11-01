from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
from types import MappingProxyType

from app.domain.enums import ComponentType, Platform


@dataclass(frozen=True, slots=True)
class Component:
    """A catalog component.

    Unknown information is represented by ``None`` (or ``Platform.UNKNOWN``),
    never by an invented value. ``specs`` keeps the original string key/value
    pairs used by compatibility rules.
    """

    id: str
    component_type: ComponentType
    name: str
    brand: str | None = None
    platform: Platform = Platform.UNKNOWN
    socket: str | None = None
    specs: Mapping[str, str] = field(default_factory=dict)
    notes: str | None = None
    spec_conflicts: tuple[str, ...] = ()
    image_url: str | None = None
    image_source_url: str | None = None
    image_verified_at: str | None = None

    def __post_init__(self) -> None:
        object.__setattr__(self, "component_type", ComponentType(self.component_type))
        object.__setattr__(self, "platform", Platform(self.platform))

        if not isinstance(self.id, str) or not self.id.strip():
            raise ValueError("component id must be a non-empty string")
        if not isinstance(self.name, str) or not self.name.strip():
            raise ValueError("component name must be a non-empty string")
        if self.brand is not None and not isinstance(self.brand, str):
            raise TypeError("component brand must be a string or None")
        if self.socket is not None:
            if not isinstance(self.socket, str):
                raise TypeError("component socket must be a string or None")
            if not self.socket.strip():
                raise ValueError("component socket must not be blank; use None when unknown")
        if self.notes is not None and not isinstance(self.notes, str):
            raise TypeError("component notes must be a string or None")

        if not isinstance(self.specs, Mapping):
            raise TypeError("component specs must be a mapping")

        normalized_specs: dict[str, str] = {}
        for key, value in self.specs.items():
            if not isinstance(key, str) or not key:
                raise ValueError("spec keys must be non-empty strings")
            if not isinstance(value, str):
                raise TypeError(f"spec value for {key!r} must be a string")
            normalized_specs[key] = value
        object.__setattr__(self, "specs", MappingProxyType(normalized_specs))

        if not isinstance(self.spec_conflicts, tuple):
            object.__setattr__(self, "spec_conflicts", tuple(self.spec_conflicts))
        seen_conflicts: set[str] = set()
        for conflict in self.spec_conflicts:
            if not isinstance(conflict, str) or not conflict.strip():
                raise ValueError("spec conflicts must be non-empty strings")
            if conflict in seen_conflicts:
                raise ValueError(f"duplicate spec conflict: {conflict}")
            seen_conflicts.add(conflict)

        if self.image_url is not None and (
            not isinstance(self.image_url, str) or not self.image_url.strip()
        ):
            raise ValueError("component image_url must be a non-empty string or None")
        if self.image_source_url is not None and (
            not isinstance(self.image_source_url, str) or not self.image_source_url.strip()
        ):
            raise ValueError("component image_source_url must be a non-empty string or None")
        if self.image_verified_at is not None and (
            not isinstance(self.image_verified_at, str) or not self.image_verified_at.strip()
        ):
            raise ValueError("component image_verified_at must be a non-empty string or None")
