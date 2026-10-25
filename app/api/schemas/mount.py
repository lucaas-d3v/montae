from __future__ import annotations

from pydantic import BaseModel, ConfigDict, Field, field_validator

from app.api.schemas.component import ComponentOut
from app.domain.enums import (
    CompatStatus,
    ComponentType,
    Currency,
    FinancialStatus,
    PowerValueBasis,
    PsuAdequacy,
    RecommendationStatus,
)
from app.mounting.build import BuildConfig


class MountRecommendRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    budget_cents: int = Field(ge=0, strict=True)
    currency: Currency = Currency.BRL
    must_use_existing: list[str] = Field(default_factory=list)
    prefer_lower_price: bool = Field(default=True, strict=True)

    @field_validator("must_use_existing")
    @classmethod
    def _validate_existing_ids(cls, value: list[str]) -> list[str]:
        if any(not component_id.strip() for component_id in value):
            raise ValueError("must_use_existing ids must be non-empty strings")
        return value


class CompatibilityCheckOut(BaseModel):
    rule: str
    status: CompatStatus
    reason: str | None = None
    code: str | None = None


class PowerComponentEstimateOut(BaseModel):
    component_id: str
    component_type: ComponentType
    watts: int
    basis: PowerValueBasis
    source: str


class PsuAssessmentOut(BaseModel):
    psu_component_id: str | None
    psu_watts: int | None
    adequacy: PsuAdequacy
    reason: str
    code: str
    method: str
    safety_margin_percent: int
    published_watts: int
    allowance_watts: int
    subtotal_watts: int
    safety_margin_watts: int
    required_watts: int | None
    power_data_complete: bool
    missing_component_ids: list[str]
    estimates: list[PowerComponentEstimateOut]

    @classmethod
    def from_domain(cls, config: BuildConfig) -> PsuAssessmentOut:
        assessment = config.psu_assessment
        return cls(
            psu_component_id=assessment.psu_component_id,
            psu_watts=assessment.psu_watts,
            adequacy=assessment.adequacy,
            reason=assessment.reason,
            code=assessment.code,
            method=assessment.method,
            safety_margin_percent=assessment.safety_margin_percent,
            published_watts=assessment.published_watts,
            allowance_watts=assessment.allowance_watts,
            subtotal_watts=assessment.subtotal_watts,
            safety_margin_watts=assessment.safety_margin_watts,
            required_watts=assessment.required_watts,
            power_data_complete=assessment.power_data_complete,
            missing_component_ids=list(assessment.missing_component_ids),
            estimates=[
                PowerComponentEstimateOut(
                    component_id=estimate.component_id,
                    component_type=estimate.component_type,
                    watts=estimate.watts,
                    basis=estimate.basis,
                    source=estimate.source,
                )
                for estimate in assessment.estimates
            ],
        )


class BuildConfigOut(BaseModel):
    id: str
    cpu: ComponentOut
    motherboard: ComponentOut
    ram: list[ComponentOut]
    storage: list[ComponentOut]
    gpu: ComponentOut | None
    psu: ComponentOut
    cooler: ComponentOut | None
    case: ComponentOut | None
    compatibility: CompatStatus
    compatibility_notes: list[str]
    compatibility_checks: list[CompatibilityCheckOut]
    psu_adequacy: PsuAdequacy
    psu_assessment: PsuAssessmentOut
    recommendation_status: RecommendationStatus
    financial_status: FinancialStatus
    total_price_cents: int | None
    known_subtotal_cents: int
    currency: Currency
    missing_price_component_ids: list[str]
    stale_price_component_ids: list[str]
    incomparable_price_component_ids: list[str]
    spec_conflict_component_ids: list[str]
    power_missing_component_ids: list[str]

    @classmethod
    def from_domain(cls, config: BuildConfig) -> BuildConfigOut:
        return cls(
            id=config.id,
            cpu=ComponentOut.from_domain(config.cpu),
            motherboard=ComponentOut.from_domain(config.motherboard),
            ram=[ComponentOut.from_domain(component) for component in config.ram],
            storage=[ComponentOut.from_domain(component) for component in config.storage],
            gpu=ComponentOut.from_domain(config.gpu) if config.gpu is not None else None,
            psu=ComponentOut.from_domain(config.psu),
            cooler=ComponentOut.from_domain(config.cooler) if config.cooler is not None else None,
            case=ComponentOut.from_domain(config.case) if config.case is not None else None,
            compatibility=config.compatibility,
            compatibility_notes=list(config.compatibility_notes),
            compatibility_checks=[
                CompatibilityCheckOut(
                    rule=check.rule,
                    status=check.status,
                    reason=check.reason,
                    code=check.code,
                )
                for check in config.checks
            ],
            psu_adequacy=config.psu_adequacy,
            psu_assessment=PsuAssessmentOut.from_domain(config),
            recommendation_status=config.recommendation_status,
            financial_status=config.financial_status,
            total_price_cents=config.total.amount_cents if config.total is not None else None,
            known_subtotal_cents=config.known_subtotal.amount_cents,
            currency=config.currency,
            missing_price_component_ids=list(config.missing_price_component_ids),
            stale_price_component_ids=list(config.stale_price_component_ids),
            incomparable_price_component_ids=list(config.incomparable_price_component_ids),
            spec_conflict_component_ids=list(config.spec_conflict_component_ids),
            power_missing_component_ids=list(config.power_missing_component_ids),
        )


class ReviewReasonOut(BaseModel):
    code: str
    message: str
    rule: str | None = None
    component_ids: list[str] = Field(default_factory=list)


class ReviewCandidateOut(BuildConfigOut):
    review_reasons: list[ReviewReasonOut]


class PageInfoOut(BaseModel):
    page: int
    page_size: int
    total: int
    total_pages: int
    has_next: bool
    next_page: int | None


class MountRecommendResponse(BaseModel):
    configs: list[BuildConfigOut]
    configs_pagination: PageInfoOut
    review_candidates: list[ReviewCandidateOut] = Field(default_factory=list)
    review_candidates_pagination: PageInfoOut
    explanation: str | None = None
