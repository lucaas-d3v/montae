from __future__ import annotations

import os

from app.api.factory import create_app
from app.catalog.loaders import DEFAULT_CATALOG_PATH, load_catalog_or_empty

_catalog_path = os.environ.get("MONTADOR_CATALOG_PATH") or str(DEFAULT_CATALOG_PATH)
app = create_app(load_catalog_or_empty(_catalog_path))
