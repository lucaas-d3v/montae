from __future__ import annotations

from pydantic import BaseModel, ConfigDict, Field, field_validator

from app.api.schemas.component import ComponentOut
from app.domain.enums import CompatStatus, Currency, FinancialStatus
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
    financial_status: FinancialStatus
    total_price_cents: int | None
    currency: Currency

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
            financial_status=config.financial_status,
            total_price_cents=config.total.amount_cents if config.total is not None else None,
            currency=config.currency,
        )


class MountRecommendResponse(BaseModel):
    configs: list[BuildConfigOut]
    explanation: str | None = None
