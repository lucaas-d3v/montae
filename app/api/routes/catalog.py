from __future__ import annotations

from fastapi import APIRouter, Request

from app.api.schemas.component import CatalogInfoOut, CatalogResponse, ComponentOut
from app.catalog.catalog import Catalog

router = APIRouter(tags=["catalog"])


@router.get("/catalog/components", response_model=CatalogResponse)
def list_components(request: Request) -> CatalogResponse:
    catalog: Catalog = request.app.state.catalog
    return CatalogResponse(
        components=[
            ComponentOut.from_domain(component, catalog)
            for component in catalog.components
        ],
        catalog=CatalogInfoOut.from_domain(catalog),
        explanation=catalog.explanation,
    )
