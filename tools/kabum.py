#!/usr/bin/env python3
"""Lê o preço das ofertas da KaBuM! nas páginas de produto e monta o lote de `precos.py aplicar`.

    python3 tools/kabum.py lote.json                  # as ofertas dos PCs recomendados
    python3 tools/kabum.py lote.json --todas          # o catálogo inteiro
    python3 tools/kabum.py lote.json --aceitar ID     # depois de conferir na loja uma mudança grande
    python3 tools/kabum.py lote.json --prontos        # também os PCs prontos de data/pc-pronto.json, gravados na hora
    python3 tools/precos.py aplicar lote.json         # grava

O robots.txt da KaBuM! libera as páginas de produto. O programa se identifica, lê uma página por vez e para na primeira recusa:
se a loja bloquear, não insista nem contorne. A Terabyte bloqueia robôs, e o preço da Amazon é proibido: os dois ficam de fora.

Preço que subiu mais de 30% é lido de novo no fim: se a página repetir o valor, entra no lote, porque anunciar o preço velho e
mais baixo seria pior. Queda de mais de 30%, produto trocado e página sem os dados não entram: aparecem no fim, para uma pessoa olhar.
"""

import argparse
import datetime as dt
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

import ofertas
from ofertas import brl, load
from precos import BIG_CHANGE, queue

AGENT = "MontaeConferePreco/1.0 (+https://montae-site.onrender.com/contato)"
READY = Path(__file__).resolve().parent.parent / "data" / "pc-pronto.json"
HOST = "https://www.kabum.com.br/produto/"
PAUSE_SECONDS = 3
# Acima disso, a alta parece vírgula fora do lugar ou outro produto: vai para uma pessoa.
MAX_RISE = 2.5


class Refused(Exception):
    """A loja recusou a leitura."""


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept": "text/html"})
    try:
        with urllib.request.urlopen(request, timeout=40) as response:
            return response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        if error.code in (401, 403, 429, 503):
            raise Refused(f"HTTP {error.code}") from error
        raise ValueError(f"a página respondeu {error.code}") from error


def cents(value):
    return round(float(value) * 100)


def read_product(html):
    """O que a página mostra: nome no endereço, preço normal, PIX, vendedor e se dá para comprar."""
    match = re.search(r'<script id="__NEXT_DATA__"[^>]*>(.*?)</script>', html, re.S)
    try:
        product = json.loads(match[1])["props"]["pageProps"]["product"]
        prices = product["prices"]
        return {
            "code": int(product["id"]),
            "slug": product["friendlyName"],
            "available": product["available"] is True,
            "price": cents(prices["price"]),
            "pix": cents(prices["priceWithDiscount"]),
            "seller": (product.get("sellerName") or "").strip(),
        }
    except (TypeError, KeyError, ValueError) as error:
        raise ValueError("a página não trouxe os dados do produto") from error


class BigChange(ValueError):
    """Mudou mais que BIG_CHANGE; `rise` diz que nenhum dos dois preços caiu tanto e que a alta não parece vírgula fora do lugar."""

    def __init__(self, message, rise):
        super().__init__(message)
        self.rise = rise


def address(url):
    match = re.fullmatch(re.escape(HOST) + r"(\d+)/([^/?#]+)", url)
    if not match:
        raise ValueError("o link aponta para um vendedor específico, e a página lida mostra só a oferta principal")
    return int(match[1]), match[2]


def entry(price, product, seen, accepted=False):
    """O registro do lote, ou ValueError com o que precisa de uma pessoa."""
    code, slug = address(price["url"])
    if product["code"] != code:
        raise ValueError(f"o endereço agora é de outro produto: {product['slug']}")
    record = {"id": price["id"], "visto_em": seen}
    if not product["available"]:
        return {**record, "esgotado": True}
    if product["slug"] != slug:
        raise ValueError(f"o produto mudou de nome: {product['slug']}")
    new, pix = product["price"], product["pix"]
    if new <= 0 or not 0 < pix <= new:
        raise ValueError(f"valores estranhos: normal {brl(new)}, PIX {brl(pix)}")
    old, old_pix = price["price_cents"], price.get("pix_price_cents")
    pairs = [(old, new)] + ([(old_pix, pix)] if old_pix else [])
    if any(abs(after - before) > before * BIG_CHANGE for before, after in pairs):
        if not accepted:
            raise BigChange(f"mudou mais de {BIG_CHANGE:.0%}: era {brl(old)}, agora {brl(new)} e PIX {brl(pix)}",
                            rise=all(before * (1 - BIG_CHANGE) <= after <= before * MAX_RISE for before, after in pairs))
        record["mudou_muito"] = True
    record.update(preco=f"{new / 100:.2f}".replace(".", ","), pix=f"{pix / 100:.2f}".replace(".", ","))
    # Quando a própria loja vende, a página põe o nome dela como vendedor.
    seller = None if product["seller"].lower().rstrip("!") in ("", "kabum") else product["seller"]
    if (seller or "") != (price.get("seller") or ""):
        record["vendedor"] = seller or ""
    return record


def now():
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def update_ready(path):
    """Grava os preços novos dos PCs prontos. A data é uma só para todos: se um falhar, nada muda. Devolve o que falta olhar."""
    data = json.loads(path.read_text(encoding="utf-8"))
    seen, problems, kept = now(), [], []
    for build in data["builds"]:
        time.sleep(PAUSE_SECONDS)
        try:
            product = read_product(fetch(build["url"]))
            old = {"id": build["name"], "url": build["url"], "price_cents": build["card_cents"], "pix_price_cents": build["pix_cents"]}
            record = entry(old, product, seen)
        except (Refused, ValueError, OSError) as error:
            problems.append(f"{build['name']}: {error}\n    {build['url']}")
            continue
        if record.get("esgotado"):
            print(f"{build['name']}: esgotado, saiu da comparação.")
            continue
        kept.append({**build, "pix_cents": product["pix"], "card_cents": product["price"]})
    if not problems and not kept:
        problems.append("todos os PCs prontos esgotaram: escolha outros")
    if not problems:
        path.write_text(json.dumps({**data, "observed_at": seen, "builds": kept}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return problems


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lê os preços da KaBuM! e monta o lote de precos.py aplicar.")
    parser.add_argument("lote", type=Path)
    parser.add_argument("--todas", action="store_true", help="inclui ofertas fora dos PCs recomendados")
    parser.add_argument("--aceitar", action="append", default=[], metavar="ID", help="aceita a mudança grande desta oferta, já conferida na loja")
    parser.add_argument("--prontos", action="store_true", help="atualiza também data/pc-pronto.json")
    args = parser.parse_args(argv)
    rows = [(price, name) for price, name, _ in queue(load(ofertas.CATALOG), args.todas) if price["url"].startswith(HOST)]
    batch, review, again, refused = [], [], [], False
    for index, (price, name) in enumerate(rows):
        try:
            address(price["url"])
            if index:
                time.sleep(PAUSE_SECONDS)
            product = read_product(fetch(price["url"]))
            batch.append(entry(price, product, now(), price["id"] in args.aceitar))
        except Refused as error:
            refused = True
            review.append(f"A loja recusou a leitura ({error}). Parei em {name}, com {len(rows) - index} por ler.")
            break
        except BigChange as error:
            if error.rise:
                again.append((price, name, product, error))
            else:
                review.append(f"{name} ({price['id']}): {error}\n    {price['url']}")
        except (ValueError, OSError) as error:
            review.append(f"{name} ({price['id']}): {error}\n    {price['url']}")
    else:
        for price, name, first, reason in again:
            time.sleep(PAUSE_SECONDS)
            try:
                second = read_product(fetch(price["url"]))
                if second != first:
                    raise ValueError(f"{reason}; a segunda leitura não repetiu o valor")
                batch.append(entry(price, second, now(), accepted=True))
                print(f"Alta grande lida duas vezes: {name}, {reason}.")
            except (Refused, ValueError, OSError) as error:
                review.append(f"{name} ({price['id']}): {error}\n    {price['url']}")
        if args.prontos:
            review += update_ready(READY)
    args.lote.write_text(json.dumps(batch, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{len(batch)} de {len(rows)} ofertas lidas para {args.lote}.")
    if review:
        print("\nPara uma pessoa olhar:\n- " + "\n- ".join(review))
    # Quem roda sozinho (`.github/workflows/atualizar-precos.yml`) para aqui: recusa ou página mudada pede uma pessoa.
    return int(refused or len(batch) * 2 < len(rows))


if __name__ == "__main__":
    sys.exit(main())
