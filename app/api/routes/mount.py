from __future__ import annotations

from collections import Counter

from fastapi import APIRouter, Request

from app.api.errors import AppError
from app.api.schemas.common import ErrorResponse
from app.api.schemas.mount import BuildConfigOut, MountRecommendRequest, MountRecommendResponse
from app.catalog.catalog import Catalog
from app.domain.enums import CompatStatus, FinancialStatus
from app.domain.mount import MountRequest
from app.mounting.build import GenerationResult
from app.mounting.errors import UnsupportedMountOptionError
from app.mounting.generator import generate

router = APIRouter(tags=["mount"])


def _no_config_details(result: GenerationResult) -> str:
    confirmed = sum(1 for c in result.configs if c.compatibility == CompatStatus.CONFIRMED)
    unknown_compatibility = len(result.configs) - confirmed
    within_budget = sum(
        1 for c in result.configs if c.financial_status == FinancialStatus.WITHIN_BUDGET
    )
    over_budget = sum(
        1 for c in result.configs if c.financial_status == FinancialStatus.OVER_BUDGET
    )
    indeterminate = sum(
        1 for c in result.configs if c.financial_status == FinancialStatus.INDETERMINATE
    )
    reasons = Counter(rejection.reason for rejection in result.rejected)
    rejection_text = (
        ", ".join(f"{reason}={count}" for reason, count in sorted(reasons.items()))
        if reasons
        else "nenhuma"
    )
    return (
        f"configurações geradas={len(result.configs)}; "
        f"compatibilidade confirmada={confirmed}; "
        f"compatibilidade desconhecida={unknown_compatibility}; "
        f"dentro do orçamento={within_budget}; "
        f"acima do orçamento={over_budget}; "
        f"custo indeterminado={indeterminate}; "
        f"limite_atingido={str(result.limit_reached).lower()}; "
        f"rejeições: {rejection_text}"
    )


@router.post(
    "/mount/recommend",
    response_model=MountRecommendResponse,
    responses={
        422: {"model": ErrorResponse, "description": "Requisição inválida ou nenhuma configuração"},
    },
)
def recommend(payload: MountRecommendRequest, request: Request) -> MountRecommendResponse:
    catalog: Catalog = request.app.state.catalog
    mount_request = MountRequest(
        budget_cents=payload.budget_cents,
        currency=payload.currency,
        must_use_existing=tuple(payload.must_use_existing),
        prefer_lower_price=payload.prefer_lower_price,
    )

    try:
        result = generate(catalog, mount_request)
    except UnsupportedMountOptionError as exc:
        raise AppError(
            422,
            "UNSUPPORTED_OPTION",
            "A opção must_use_existing ainda não é suportada.",
            str(exc),
        ) from exc

    eligible = [
        config
        for config in result.configs
        if config.compatibility == CompatStatus.CONFIRMED
        and config.financial_status == FinancialStatus.WITHIN_BUDGET
    ]

    if not eligible:
        raise AppError(
            422,
            "NO_CONFIG_MATCH",
            "Não foi possível montar uma configuração que atenda aos requisitos.",
            _no_config_details(result),
        )

    return MountRecommendResponse(
        configs=[BuildConfigOut.from_domain(config) for config in eligible],
        explanation=None,
    )


@router.post(
    "/mount/compare",
    status_code=501,
    response_model=ErrorResponse,
    responses={501: {"model": ErrorResponse, "description": "Endpoint ainda não implementado"}},
)
def compare() -> ErrorResponse:
    raise AppError(
        501,
        "NOT_IMPLEMENTED",
        "Endpoint não implementado nesta etapa.",
        "A comparação exige configurações armazenadas; não há persistência nesta etapa.",
    )
