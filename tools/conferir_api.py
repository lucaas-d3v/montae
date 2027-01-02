#!/usr/bin/env python3
"""Espera a API no ar servir os mesmos preços de data/catalog.json. Sai com erro se ela ficar para trás do site.

    python3 tools/conferir_api.py [--minutos 30] [--api https://montae.onrender.com]
"""

import argparse
import json
import sys
import time
import urllib.request
from pathlib import Path

CATALOG = Path(__file__).resolve().parent.parent / "data" / "catalog.json"


def different(catalog, answer):
    """Ids das ofertas que a API não tem, ou tem com outro preço, outro vendedor ou outro estoque."""
    served = {price["id"]: price for part in answer["components"] for price in part["prices"]}
    parts = {part["id"] for part in answer["components"]}
    fields = ("price_cents", "in_stock", "sold_by")
    return [
        price["id"]
        for price in catalog["prices"]
        # Oferta de kit não aparece nas peças.
        if (price["id"] in served or price["component_id"] in parts)
        and any(served.get(price["id"], {}).get(field) != price.get(field) for field in fields)
    ]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--api", default="https://montae.onrender.com")
    parser.add_argument("--minutos", type=float, default=30)
    args = parser.parse_args(argv)
    catalog = json.loads(CATALOG.read_text(encoding="utf-8"))
    end = time.monotonic() + args.minutos * 60
    while True:
        try:
            with urllib.request.urlopen(f"{args.api}/api/v1/catalog/components", timeout=90) as response:
                wrong = different(catalog, json.load(response))
            if not wrong:
                print("A API serve os mesmos preços do catálogo.")
                return
            reason = f"{len(wrong)} ofertas diferentes, como {wrong[0]}"
        except (OSError, ValueError, KeyError) as error:
            reason = f"a API não respondeu direito ({type(error).__name__})"
        if time.monotonic() >= end:
            sys.exit(f"A API está atrás do site: {reason}. Veja os testes da main e o painel do Render.")
        time.sleep(20)


if __name__ == "__main__":
    main()
