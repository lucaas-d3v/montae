from __future__ import annotations

from fastapi import APIRouter, FastAPI
from fastapi.middleware.cors import CORSMiddleware

from app.api.exception_handlers import register_exception_handlers
from app.api.routes import catalog as catalog_routes
from app.api.routes import health as health_routes
from app.api.routes import mount as mount_routes
from app.catalog.catalog import Catalog

API_PREFIX = "/api/v1"


def create_app(catalog: Catalog | None = None) -> FastAPI:
    application = FastAPI(
        title="Montador PC API",
        version="0.1.0",
        description=(
            "API para catálogo e recomendação de montagens de PCs. "
            "Compatibilidade desconhecida nunca é tratada como compatibilidade confirmada."
        ),
    )

    application.add_middleware(
        CORSMiddleware,
        allow_origins=[
            "http://localhost:5173",
            "http://127.0.0.1:5173",
            "http://localhost:4173",
            "http://127.0.0.1:4173",
        ],
        allow_credentials=True,
        allow_methods=["*"],
        allow_headers=["*"],
    )

    application.state.catalog = catalog if catalog is not None else Catalog.empty()
    register_exception_handlers(application)

    api_router = APIRouter(prefix=API_PREFIX)
    api_router.include_router(catalog_routes.router)
    api_router.include_router(mount_routes.router)

    application.include_router(health_routes.router)
    application.include_router(api_router)
    return application
