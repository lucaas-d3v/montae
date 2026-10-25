from __future__ import annotations

from collections import Counter

from fastapi import APIRouter, Request

from app.api.errors import AppError
from app.api.schemas.common import ErrorResponse
from app.api.schemas.mount import (
    BuildConfigOut,
    MountRecommendRequest,
    MountRecommendResponse,
    ReviewCandidateOut,
    ReviewReasonOut,
)
from app.catalog.catalog import Catalog
from app.domain.enums import CompatStatus, Currency, FinancialStatus
from app.domain.mount import MountRequest
from app.domain.price import Money
from app.mounting.build import BuildConfig, GenerationResult
from app.mounting.errors import UnsupportedMountOptionError
from app.mounting.generator import generate

router = APIRouter(tags=["mount"])


def _format_money(money: Money) -> str:
    if money.currency != Currency.BRL:
        return f"{money.currency.value} {money.amount_cents / 100:.2f}"
    reais, cents = divmod(money.amount_cents, 100)
    return f"R$ {reais:,}".replace(",", ".") + f",{cents:02d}"


def _no_config_details(result: GenerationResult, catalog: Catalog) -> str:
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
    reasons = Counter(
        f"{rejection.reason}:{rejection.detail}" if rejection.detail else rejection.reason
        for rejection in result.rejected
    )
    rejection_text = (
        ", ".join(f"{reason}={count}" for reason, count in sorted(reasons.items()))
        if reasons
        else "nenhuma"
    )
    catalog_text = f"catálogo={catalog.state.value}; componentes={len(catalog.components)}"
    if catalog.explanation:
        catalog_text += f"; explicação do catálogo: {catalog.explanation}"
    return (
        f"{catalog_text}; "
        f"configurações geradas={len(result.configs)}; "
        f"compatibilidade confirmada={confirmed}; "
        f"compatibilidade desconhecida={unknown_compatibility}; "
        f"dentro do orçamento={within_budget}; "
        f"acima do orçamento={over_budget}; "
        f"custo indeterminado={indeterminate}; "
        f"limite_atingido={str(result.limit_reached).lower()}; "
        f"rejeições: {rejection_text}"
    )


def _review_reasons(config: BuildConfig) -> list[ReviewReasonOut]:
    reasons: list[ReviewReasonOut] = []

    if config.compatibility == CompatStatus.UNKNOWN:
        unknown_checks = [check for check in config.checks if check.status == CompatStatus.UNKNOWN]
        if not unknown_checks:
            reasons.append(
                ReviewReasonOut(
                    code="compatibility_unknown",
                    message="A compatibilidade não pôde ser confirmada.",
                )
            )
        for check in unknown_checks:
            component_ids = list(config.power_missing_component_ids) if check.rule == "psu" else []
            if check.rule == "psu" and component_ids:
                message = (
                    "Dados de consumo ausentes para: "
                    + ", ".join(component_ids)
                    + "; a potência da fonte não pode ser confirmada."
                )
            else:
                message = check.reason or "Dados insuficientes para confirmar a compatibilidade."
            reasons.append(
                ReviewReasonOut(
                    code="compatibility_unknown",
                    message=message,
                    rule=check.rule,
                    component_ids=component_ids,
                )
            )

    if config.financial_status == FinancialStatus.OVER_BUDGET:
        total = _format_money(config.total) if config.total is not None else "desconhecido"
        reasons.append(
            ReviewReasonOut(
                code="over_budget",
                message=(
                    f"O total {total} excede o orçamento; "
                    f"subtotal conhecido: {_format_money(config.known_subtotal)}."
                ),
            )
        )
    elif config.financial_status == FinancialStatus.INDETERMINATE:
        missing = ", ".join(config.missing_price_component_ids) or "componentes sem preço"
        reasons.append(
            ReviewReasonOut(
                code="cost_indeterminate",
                message=(
                    f"Faltam preços em {config.currency.value} para: {missing}. "
                    f"Subtotal conhecido: {_format_money(config.known_subtotal)}."
                ),
                component_ids=list(config.missing_price_component_ids),
            )
        )

    if config.stale_price_component_ids:
        stale = ", ".join(config.stale_price_component_ids)
        reasons.append(
            ReviewReasonOut(
                code="stale_price",
                message=f"Preços desatualizados para: {stale}.",
                component_ids=list(config.stale_price_component_ids),
            )
        )

    if not reasons:
        reasons.append(
            ReviewReasonOut(
                code="not_recommended",
                message="A configuração não atende aos critérios de recomendação.",
            )
        )
    return reasons


def _is_recommendable(config: BuildConfig) -> bool:
    return (
        config.compatibility == CompatStatus.CONFIRMED
        and config.financial_status == FinancialStatus.WITHIN_BUDGET
        and not config.missing_price_component_ids
        and not config.stale_price_component_ids
    )


def _explanation(result: GenerationResult, reviewed: list[BuildConfig]) -> str | None:
    if not reviewed:
        return None
    codes = Counter(reason.code for config in reviewed for reason in _review_reasons(config))
    reason_text = ", ".join(f"{code}={count}" for code, count in sorted(codes.items()))
    cheapest = reviewed[0]
    cheapest_reasons = "; ".join(reason.message for reason in _review_reasons(cheapest))
    return (
        "Nenhuma configuração atende simultaneamente a compatibilidade confirmada, "
        "preço atual e orçamento. "
        f"Foram geradas {len(result.configs)} configurações e "
        f"{len(reviewed)} estão em review_candidates. "
        f"Motivos: {reason_text}. "
        f"Primeiro candidato na ordem determinística: {cheapest.id}. {cheapest_reasons}"
    )


@router.post(
    "/mount/recommend",
    response_model=MountRecommendResponse,
    responses={
        200: {
            "description": (
                "Configurações recomendadas e/ou candidatos para revisão. "
                "Quando existem configurações geradas mas nenhuma é recomendável, "
                "a resposta é 200 com configs vazio, review_candidates e explanation. "
                "O status 422 é reservado para quando nenhuma configuração pôde ser gerada."
            )
        },
        422: {
            "model": ErrorResponse,
            "description": "Requisição inválida ou nenhuma configuração gerada",
        },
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

    if not result.configs:
        raise AppError(
            422,
            "NO_CONFIG_MATCH",
            "Não foi possível gerar nenhuma configuração com o catálogo atual.",
            _no_config_details(result, catalog),
        )

    recommended = [config for config in result.configs if _is_recommendable(config)]
    reviewed = [config for config in result.configs if not _is_recommendable(config)]

    return MountRecommendResponse(
        configs=[BuildConfigOut.from_domain(config) for config in recommended],
        review_candidates=[
            ReviewCandidateOut(
                **BuildConfigOut.from_domain(config).model_dump(),
                review_reasons=_review_reasons(config),
            )
            for config in reviewed
        ],
        explanation=_explanation(result, reviewed) if not recommended else None,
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
