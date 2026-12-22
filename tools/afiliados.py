#!/usr/bin/env python3
"""Preenche os links de afiliado do catálogo, uma loja inteira por vez.

    python3 tools/afiliados.py listar
    python3 tools/afiliados.py preencher --loja kabum
    python3 tools/afiliados.py preencher --loja amazon --tag SEU-ID-20
    python3 tools/afiliados.py remover --loja kabum

Só preencha depois que o programa da loja aprovar o Montaê. Guia: docs/AFFILIATES.md.
"""

import argparse
import collections
import json
import re
import sys
import urllib.parse

import ofertas
from ofertas import load

STORES = {"kabum": "KaBuM!", "amazon": "Amazon Brasil"}
# Os mesmos números que o carregador do backend exige; `test_afiliados.py` confere.
AWIN_MERCHANT = "17729"
AWIN_PUBLISHER = "3196224"
AMAZON_TAG = re.compile(r"[a-z0-9][a-z0-9-]{1,60}-20")


def kabum_link(url, _tag=None):
    return "https://www.awin1.com/cread.php?" + urllib.parse.urlencode(
        {"awinmid": AWIN_MERCHANT, "awinaffid": AWIN_PUBLISHER, "ued": url}
    )


def amazon_link(url, tag):
    parts = urllib.parse.urlsplit(url)
    query = [(key, value) for key, value in urllib.parse.parse_qsl(parts.query) if key != "tag"]
    return urllib.parse.urlunsplit(parts._replace(query=urllib.parse.urlencode([*query, ("tag", tag)])))


LINKS = {"kabum": kabum_link, "amazon": amazon_link}


def save(catalog):
    ofertas.CATALOG.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def with_affiliate(price, link):
    """Mantém `affiliate_url` logo depois de `url`, para o diff do catálogo ficar legível."""
    result = {}
    for key, value in price.items():
        if key == "affiliate_url":
            continue
        result[key] = value
        if key == "url" and link:
            result["affiliate_url"] = link
    return result


def command_list(_args):
    count = collections.Counter((p["store"], bool(p.get("affiliate_url"))) for p in load(ofertas.CATALOG)["prices"])
    for store in sorted({store for store, _ in count}):
        paid, total = count[store, True], count[store, True] + count[store, False]
        print(f"{store:<14} {paid} de {total} ofertas com link de afiliado")


def change(store, link):
    catalog = load(ofertas.CATALOG)
    changed = 0
    for index, price in enumerate(catalog["prices"]):
        if price["store"] != STORES[store] or not price.get("url"):
            continue
        updated = with_affiliate(price, link(price["url"]) if link else None)
        changed += updated != price
        catalog["prices"][index] = updated
    if changed:
        save(catalog)
    return changed


def command_fill(args):
    if args.loja == "amazon" and not AMAZON_TAG.fullmatch(args.tag or ""):
        sys.exit("Informe --tag com o seu ID do Amazon Associados, que termina em -20.")
    changed = change(args.loja, lambda url: LINKS[args.loja](url, args.tag))
    print(f"{changed} links preenchidos em {STORES[args.loja]}. Rode `make test`, abra dois links e confira se chegam ao produto certo.")


def command_remove(args):
    print(f"{change(args.loja, None)} links de afiliado retirados de {STORES[args.loja]}. Os botões voltam a abrir o anúncio direto.")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Preenche os links de afiliado do catálogo.")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("listar", help="quantas ofertas já têm link de afiliado").set_defaults(run=command_list)
    fill = commands.add_parser("preencher", help="põe o link de afiliado em todas as ofertas da loja")
    fill.add_argument("--tag", help="ID do Amazon Associados")
    fill.set_defaults(run=command_fill)
    remove = commands.add_parser("remover", help="tira os links de afiliado da loja")
    remove.set_defaults(run=command_remove)
    for command in (fill, remove):
        command.add_argument("--loja", required=True, choices=sorted(STORES))
    args = parser.parse_args(argv)
    args.run(args)


if __name__ == "__main__":
    main()
