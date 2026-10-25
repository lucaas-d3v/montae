from __future__ import annotations

from collections import Counter
from typing import Annotated

from fastapi import APIRouter, Query, Request

from app.api.errors import AppError
from app.api.schemas.common import ErrorResponse
from app.api.schemas.mount import (
    BuildConfigOut,
    MountRecommendRequest,
    MountRecommendResponse,
    PageInfoOut,
    ReviewCandidateOut,
    ReviewReasonOut,
)
from app.catalog.catalog import Catalog
from app.domain.enums import (
    CompatStatus,
    Currency,
    FinancialStatus,
    PsuAdequacy,
    RecommendationStatus,
)
from app.domain.mount import MountRequest
from app.domain.price import Money
from app.mounting.build import BuildConfig, GenerationResult
from app.mounting.errors import UnsupportedMountOptionError
from app.mounting.generator import generate

router = APIRouter(tags=["mount"])

DEFAULT_PAGE_SIZE = 20
MAX_PAGE_SIZE = 100


def _format_money(money: Money) -> str:
    if money.currency != Currency.BRL:
        return f"{money.currency.value} {money.amount_cents / 100:.2f}"
    reais, cents = divmod(money.amount_cents, 100)
    return f"R$ {reais:,}".replace(",", ".") + f",{cents:02d}"


def _no_config_details(result: GenerationResult, catalog: Catalog) -> str:
    recommended = sum(
        1 for c in result.configs if c.recommendation_status == RecommendationStatus.RECOMMENDED
    )
    review = len(result.configs) - recommended
    compatibility_confirmed = sum(
        1 for c in result.configs if c.compatibility == CompatStatus.CONFIRMED
    )
    compatibility_unknown = len(result.configs) - compatibility_confirmed
    psu_counts = Counter(config.psu_adequacy for config in result.configs)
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
        f"recomendadas={recommended}; "
        f"em revisão={review}; "
        f"compatibilidade confirmada={compatibility_confirmed}; "
        f"compatibilidade desconhecida={compatibility_unknown}; "
        f"fonte adequada pelo modelo={psu_counts[PsuAdequacy.ADEQUATE_BY_MODEL]}; "
        f"fonte confirmada={psu_counts[PsuAdequacy.CONFIRMED]}; "
        f"fonte desconhecida={psu_counts[PsuAdequacy.UNKNOWN]}; "
        f"fonte insuficiente={psu_counts[PsuAdequacy.INSUFFICIENT]}; "
        f"dentro do orçamento={within_budget}; "
        f"acima do orçamento={over_budget}; "
        f"custo indeterminado={indeterminate}; "
        f"limite_atingido={str(result.limit_reached).lower()}; "
        f"rejeições: {rejection_text}"
    )


def _review_reasons(config: BuildConfig) -> list[ReviewReasonOut]:
    reasons: list[ReviewReasonOut] = []
    assessment = config.psu_assessment

    if config.compatibility == CompatStatus.UNKNOWN:
        unknown_checks = [check for check in config.checks if check.status == CompatStatus.UNKNOWN]
        if not unknown_checks:
            reasons.append(
                ReviewReasonOut(
                    code="compatibility_unknown",
                    message="A compatibilidade dos componentes não pôde ser confirmada.",
                )
            )
        for check in unknown_checks:
            component_ids: list[str] = []
            if check.rule == "ram":
                component_ids = [component.id for component in config.ram]
            elif check.rule == "cpu_motherboard":
                component_ids = [config.cpu.id, config.motherboard.id]
            reasons.append(
                ReviewReasonOut(
                    code="compatibility_unknown",
                    message=check.reason or "Dados insuficientes para confirmar a compatibilidade.",
                    rule=check.rule,
                    component_ids=component_ids,
                )
            )

    if config.psu_adequacy == PsuAdequacy.UNKNOWN:
        if assessment.code == "missing_power_data":
            missing = ", ".join(assessment.missing_component_ids)
            message = (
                f"Dados publicados de consumo ausentes para: {missing}; "
                "a adequação da fonte não pode ser confirmada."
            )
            component_ids = list(assessment.missing_component_ids)
        elif assessment.code in {"missing_psu_wattage", "invalid_psu_wattage"}:
            message = "A potência nominal da fonte não está disponível de forma utilizável."
            component_ids = [config.psu.id]
        else:
            message = assessment.reason
            component_ids = list(assessment.missing_component_ids)
        reasons.append(
            ReviewReasonOut(
                code="psu_unknown",
                message=message,
                rule="psu",
                component_ids=component_ids,
            )
        )
    elif config.psu_adequacy == PsuAdequacy.INSUFFICIENT:
        reasons.append(
            ReviewReasonOut(
                code="psu_insufficient",
                message=assessment.reason,
                rule="psu",
                component_ids=[config.psu.id],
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

    if config.incomparable_price_component_ids:
        incomparable = ", ".join(config.incomparable_price_component_ids)
        reasons.append(
            ReviewReasonOut(
                code="incomparable_price",
                message=(
                    f"Há preço apenas em outra moeda para: {incomparable}; "
                    "nenhuma conversão foi feita."
                ),
                component_ids=list(config.incomparable_price_component_ids),
            )
        )

    if config.spec_conflict_component_ids:
        conflicts = ", ".join(config.spec_conflict_component_ids)
        reasons.append(
            ReviewReasonOut(
                code="spec_conflict",
                message=f"Há conflito de especificações registrado para: {conflicts}.",
                component_ids=list(config.spec_conflict_component_ids),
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


def _explanation(result: GenerationResult, reviewed: list[BuildConfig]) -> str | None:
    if not reviewed:
        return None
    codes = Counter(reason.code for config in reviewed for reason in _review_reasons(config))
    reason_text = ", ".join(f"{code}={count}" for code, count in sorted(codes.items()))
    cheapest = reviewed[0]
    cheapest_reasons = "; ".join(reason.message for reason in _review_reasons(cheapest))
    return (
        "Nenhuma configuração atende simultaneamente a compatibilidade confirmada, "
        "adequação da fonte suficiente (adequate_by_model ou confirmed), "
        "preço atual e orçamento. "
        f"Foram geradas {len(result.configs)} configurações e "
        f"{len(reviewed)} estão em review_candidates. "
        f"Motivos: {reason_text}. "
        f"Primeiro candidato na ordem determinística: {cheapest.id}. {cheapest_reasons}"
    )


def _paginate(
    items: list[BuildConfig],
    page: int,
    page_size: int,
) -> tuple[list[BuildConfig], PageInfoOut]:
    total = len(items)
    total_pages = (total + page_size - 1) // page_size if total else 0
    start = (page - 1) * page_size
    selected = items[start : start + page_size]
    has_next = page < total_pages
    return selected, PageInfoOut(
        page=page,
        page_size=page_size,
        total=total,
        total_pages=total_pages,
        has_next=has_next,
        next_page=page + 1 if has_next else None,
    )


@router.post(
    "/mount/recommend",
    response_model=MountRecommendResponse,
    responses={
        200: {
            "description": (
                "Configurações recomendadas e/ou candidatos para revisão, com "
                "paginação independente. Quando existem configurações geradas mas "
                "nenhuma é recomendável, a resposta é 200 com configs vazio, "
                "review_candidates e explanation. O status 422 é reservado para "
                "quando nenhuma configuração pôde ser gerada."
            )
        },
        422: {
            "model": ErrorResponse,
            "description": "Requisição inválida ou nenhuma configuração gerada",
        },
    },
)
def recommend(
    payload: MountRecommendRequest,
    request: Request,
    config_page: Annotated[int, Query(ge=1)] = 1,
    config_page_size: Annotated[int, Query(ge=1, le=MAX_PAGE_SIZE)] = DEFAULT_PAGE_SIZE,
    review_page: Annotated[int, Query(ge=1)] = 1,
    review_page_size: Annotated[int, Query(ge=1, le=MAX_PAGE_SIZE)] = DEFAULT_PAGE_SIZE,
) -> MountRecommendResponse:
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

    recommended = [
        config
        for config in result.configs
        if config.recommendation_status == RecommendationStatus.RECOMMENDED
    ]
    reviewed = [
        config
        for config in result.configs
        if config.recommendation_status != RecommendationStatus.RECOMMENDED
    ]

    recommended_page, configs_pagination = _paginate(recommended, config_page, config_page_size)
    reviewed_page, review_pagination = _paginate(reviewed, review_page, review_page_size)

    return MountRecommendResponse(
        configs=[BuildConfigOut.from_domain(config) for config in recommended_page],
        configs_pagination=configs_pagination,
        review_candidates=[
            ReviewCandidateOut(
                **BuildConfigOut.from_domain(config).model_dump(),
                review_reasons=_review_reasons(config),
            )
            for config in reviewed_page
        ],
        review_candidates_pagination=review_pagination,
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
