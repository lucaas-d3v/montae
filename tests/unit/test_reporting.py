from __future__ import annotations

from dataclasses import replace

from app.api.routes.mount import _no_config_details
from app.catalog.catalog import Catalog
from app.domain.enums import Currency, PsuAdequacy, RecommendationStatus
from app.domain.mount import MountRequest
from app.mounting.build import BuildConfig, GenerationResult
from app.mounting.generator import generate
from tests.helpers import make_standard_catalog


def test_no_config_details_counts_each_psu_state_separately() -> None:
    catalog = make_standard_catalog()
    result = generate(catalog, MountRequest(budget_cents=1_000_000, currency=Currency.BRL))
    base = result.configs[0]

    def with_adequacy(adequacy: PsuAdequacy) -> BuildConfig:
        return replace(
            base,
            psu_assessment=replace(base.psu_assessment, adequacy=adequacy),
            recommendation_status=RecommendationStatus.REVIEW,
        )

    details = _no_config_details(
        GenerationResult(
            configs=(
                with_adequacy(PsuAdequacy.ADEQUATE_BY_MODEL),
                with_adequacy(PsuAdequacy.CONFIRMED),
                with_adequacy(PsuAdequacy.UNKNOWN),
            )
        ),
        Catalog.empty(),
    )

    assert "fonte adequada pelo modelo=1" in details
    assert "fonte confirmada=1" in details
    assert "fonte desconhecida=1" in details
    assert "fonte insuficiente=0" in details
