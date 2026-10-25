from __future__ import annotations

from collections.abc import Sequence

from app.domain.enums import CompatStatus, FinancialStatus, PsuAdequacy, RecommendationStatus
from app.mounting.build import BuildConfig

_FINANCIAL_PRIORITY = {
    FinancialStatus.WITHIN_BUDGET: 0,
    FinancialStatus.OVER_BUDGET: 1,
    FinancialStatus.INDETERMINATE: 2,
}
_PSU_PRIORITY = {
    PsuAdequacy.CONFIRMED: 0,
    PsuAdequacy.ADEQUATE_BY_MODEL: 0,
    PsuAdequacy.UNKNOWN: 1,
    PsuAdequacy.INSUFFICIENT: 2,
}


def score_by_price(total_cents: int, price_weight: float) -> float:
    """Legacy price score, preserved for ranking compatibility.

    Lower totals produce a higher score. A non-positive weight makes every
    candidate score zero; the deterministic total/id tie-breakers still apply.
    """
    weight = max(price_weight, 0.0)
    if weight == 0.0:
        return 0.0
    return weight / (1.0 + total_cents / 100_000.0)


def rank_configs(
    configs: Sequence[BuildConfig],
    *,
    prefer_lower_price: bool = True,
) -> tuple[BuildConfig, ...]:
    """Return configs in deterministic recommendation order.

    Recommended builds come first. Remaining builds are grouped by component
    compatibility, then PSU adequacy, then financial state. Within each group,
    known totals are ordered by the preserved price score and then by id.
    Unknown totals are never treated as the lowest price: they are placed after
    known totals in their group and tie-broken by id.
    """
    price_weight = 1.0 if prefer_lower_price else 0.0
    known_currencies = {config.total.currency for config in configs if config.total is not None}
    if len(known_currencies) > 1:
        raise ValueError("cannot rank configurations with totals in different currencies")

    def key(config: BuildConfig) -> tuple[object, ...]:
        recommendation_rank = (
            0 if config.recommendation_status == RecommendationStatus.RECOMMENDED else 1
        )
        compatibility_rank = 0 if config.compatibility == CompatStatus.CONFIRMED else 1
        psu_rank = _PSU_PRIORITY[config.psu_adequacy]
        financial_rank = _FINANCIAL_PRIORITY[config.financial_status]

        if config.total is None:
            price_key: tuple[object, ...] = (1, 0, 0.0)
        else:
            price_key = (
                0,
                config.total.amount_cents,
                -score_by_price(config.total.amount_cents, price_weight),
            )

        return (
            recommendation_rank,
            compatibility_rank,
            psu_rank,
            financial_rank,
            price_key,
            config.id,
        )

    return tuple(sorted(configs, key=key))
