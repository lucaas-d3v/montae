from __future__ import annotations

from enum import StrEnum


class ComponentType(StrEnum):
    CPU = "cpu"
    MOTHERBOARD = "motherboard"
    RAM = "ram"
    STORAGE = "storage"
    GPU = "gpu"
    PSU = "psu"
    COOLER = "cooler"
    CASE = "case"
    OTHER = "other"


class Platform(StrEnum):
    AMD_AM4 = "amd_am4"
    AMD_AM5 = "amd_am5"
    INTEL_LGA1700 = "intel_lga1700"
    INTEL_LGA1851 = "intel_lga1851"
    INTEL_X99 = "intel_x99"
    INTEL_XEON_LGA2011_3 = "intel_xeon_lga2011_3"
    UNKNOWN = "unknown"


class Currency(StrEnum):
    """Supported currency codes.

    Only BRL is used by the current product. Other codes exist so that price
    records can preserve their original currency. No conversion is performed.
    """

    BRL = "BRL"
    USD = "USD"
    EUR = "EUR"


class CompatStatus(StrEnum):
    CONFIRMED = "confirmed"
    UNKNOWN = "unknown"
    INCOMPATIBLE = "incompatible"


class FinancialStatus(StrEnum):
    WITHIN_BUDGET = "within_budget"
    OVER_BUDGET = "over_budget"
    INDETERMINATE = "indeterminate"


class CatalogState(StrEnum):
    """State of the catalog loaded by the application.

    ``LOADED`` means a catalog file (or injected catalog) was accepted and has
    components. ``EMPTY`` means a valid catalog was loaded but contains no
    components. ``UNAVAILABLE`` means the expected file was not found.
    """

    LOADED = "loaded"
    EMPTY = "empty"
    UNAVAILABLE = "unavailable"
