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


class PsuAdequacy(StrEnum):
    """Independent state of the power-supply adequacy assessment.

    This is intentionally separate from component compatibility: confirming a
    socket or memory type says nothing about whether the PSU can power the
    build. Missing model data keeps the state ``unknown`` instead of turning it
    into either a confirmation or an incompatibility.

    ``adequate_by_model`` is the positive state produced by the documented
    estimate model. ``confirmed`` is reserved for direct evidence and is not
    emitted by ``psu-v1``; it must not be used to mask estimated sufficiency.
    """

    ADEQUATE_BY_MODEL = "adequate_by_model"
    INSUFFICIENT = "insufficient"
    UNKNOWN = "unknown"
    CONFIRMED = "confirmed"


class RecommendationStatus(StrEnum):
    """Whether a generated build satisfies every documented recommendation rule."""

    RECOMMENDED = "recommended"
    REVIEW = "review"


class PowerValueBasis(StrEnum):
    """Where a power value used by the PSU assessment came from."""

    PUBLISHED = "published"
    MODEL_ESTIMATE = "model_estimate"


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
