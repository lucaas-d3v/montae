#!/usr/bin/env python3
"""Confere os preços cadastrados, começando pelos que vencem primeiro.

    python3 tools/precos.py listar             # o que vence e quando
    python3 tools/precos.py conferir --abrir   # abre cada anúncio e pergunta o preço
    python3 tools/precos.py conferir --todas   # inclui peças fora dos PCs recomendados

Preço com 30 dias não entra em recomendação. Só confirme o que você viu na página. Guia: docs/process/ATUALIZACAO_PRECOS.md.
"""

import argparse
import datetime as dt
import json
import re
import sys
import webbrowser

import ofertas
from ofertas import ROOT, brl, load, now_iso, to_cents

GUIDES = ROOT / "frontend" / "guides" / "guides.json"
# Iguais a DEFAULT_MAX_PRICE_AGE_DAYS, no backend.
MAX_AGE = dt.timedelta(days=30)
# Diferença que pede confirmação: costuma ser vírgula fora do lugar ou outro produto.
BIG_CHANGE = 0.30


def expires(price):
    return dt.datetime.fromisoformat(price["observed_at"].replace("Z", "+00:00")) + MAX_AGE


def queue(catalog, include_all):
    """Primeiro as ofertas dos PCs recomendados, porque sem elas o site fica sem resposta; depois, por vencimento."""
    guides = load(GUIDES)
    # Dois pentes usam a oferta de um: o id do guia termina em "-x2".
    used = {part["priceId"].removesuffix("-x2") for budget in guides["budgets"] for part in budget["build"]["parts"]}
    names = {component["id"]: component["short_name"] for component in catalog["components"] if "pair_of" not in component}
    names.update({kit["id"]: f"Kit: {kit['name']}" for kit in catalog.get("kits", [])})
    rows = [(price, names[price["component_id"]], price["id"] in used) for price in catalog["prices"]]
    return sorted((row for row in rows if include_all or row[2]), key=lambda row: (not row[2], expires(row[0])))


def describe(price):
    pix = price.get("pix_price_cents")
    stock = "" if price["in_stock"] else ", esgotado"
    return brl(price["price_cents"]) + (f", PIX {brl(pix)}" if pix is not None else "") + stock


def parse_price(text):
    """Um preço ou as parcelas do cartão: "482,22" ou "10x349,87"."""
    match = re.fullmatch(r"(\d{1,2})\s*x\s*(?:de\s*)?(.+)", text.strip().lower())
    cents = int(match[1]) * to_cents(match[2]) if match else to_cents(text)
    if cents <= 0:
        raise ValueError(text)
    return cents


def rewrite_note(note, pix_cents):
    """Troca os valores antigos da nota e guarda o que continua valendo, como o vendedor."""
    stale = re.compile(r"preço regular|valor à vista|a página mostrava", re.I)
    kept = [part.strip().rstrip(".") for part in note.split("; ") if not stale.search(part)]
    pix = [f"valor à vista/PIX exibido: {brl(pix_cents)}"] if pix_cents is not None else []
    return "; ".join(["Preço regular registrado", *pix, *[part for part in kept if part]]) + "."


def renew(price, cents, pix_cents, in_stock, observed_at):
    changed = (cents, pix_cents) != (price["price_cents"], price.get("pix_price_cents"))
    price.update(price_cents=cents, in_stock=in_stock, observed_at=observed_at, origin="manual")
    if pix_cents is None:
        price.pop("pix_price_cents", None)
    else:
        price["pix_price_cents"] = pix_cents
    if changed:
        price["note"] = rewrite_note(price.get("note", ""), pix_cents)


def ask_price(price):
    """Pergunta até ter uma resposta válida. Devolve (preço, PIX, em estoque) ou "pular" / "sair"."""
    while True:
        answer = input("  Preço normal ou parcelas (Enter = igual, e = esgotado, p = pular, s = sair): ").strip().lower()
        if answer in ("p", "s"):
            return "pular" if answer == "p" else "sair"
        old, old_pix = price["price_cents"], price.get("pix_price_cents")
        if answer == "e":
            return old, old_pix, False
        try:
            cents = parse_price(answer) if answer else old
            answer = input("  No PIX (Enter = igual, 0 = a loja não mostra): ").strip()
            pix = old_pix if not answer else None if answer == "0" else parse_price(answer)
        except (ValueError, ArithmeticError):
            print("  Não entendi. Escreva como 482,22 ou 10x349,87.")
            continue
        if pix is not None and pix > cents:
            print(f"  O PIX ({brl(pix)}) ficou maior que o preço normal ({brl(cents)}). Confira os dois.")
            continue
        pairs = [(old, cents)] + ([(old_pix, pix)] if old_pix and pix else [])
        if any(abs(new - before) > before * BIG_CHANGE for before, new in pairs):
            if input(f"  Mudou bastante: era {describe(price)}. É a mesma peça e o valor está certo? (s/n) ").strip().lower() != "s":
                continue
        return cents, pix, True


def command_list(args):
    rows = queue(load(ofertas.CATALOG), args.todas)
    now = dt.datetime.now(dt.timezone.utc)
    for price, name, used in rows:
        left = (expires(price) - now).days
        when = "vencido" if expires(price) <= now else "vence hoje" if left == 0 else f"vence em {left} dia{'s' if left > 1 else ''}"
        print(f"{when:<17} {name:<28} {price['store']:<14} {describe(price)}{'' if used else '  (fora dos PCs recomendados)'}\n"
              f"{'':<17} {price['url']}")
    print(f"{len(rows)} ofertas. Para conferir uma por uma: python3 tools/precos.py conferir --abrir")


def command_check(args):
    catalog = load(ofertas.CATALOG)
    rows = [row for row in queue(catalog, args.todas) if not args.peca or row[0]["component_id"] in args.peca]
    done = 0
    for number, (price, name, _) in enumerate(rows, 1):
        print(f"\n{number} de {len(rows)}: {name} na {price['store']}\n  Era {describe(price)}\n  {price['url']}")
        if price.get("import_tax_cents") is not None:
            print("  Oferta importada: atualize com tools/ofertas.py, que recalcula o imposto.")
            continue
        if "amazon" in price["store"].lower():
            print("  Preço da Amazon só pode vir da API oficial dela, nunca digitado (docs/AFFILIATES.md).")
            continue
        if args.abrir:
            webbrowser.open(price["url"])
        try:
            answer = ask_price(price)
        except (EOFError, KeyboardInterrupt):
            answer = "sair"
        if answer == "sair":
            break
        if answer == "pular":
            continue
        observed_at = now_iso()
        renew(price, *answer, observed_at)
        catalog["updated_at"] = max(catalog["updated_at"], observed_at)
        # Grava a cada resposta: parar no meio não perde o que já foi conferido.
        ofertas.CATALOG.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        done += 1
    print(f"\n{done} ofertas conferidas." + (" Agora siga o passo 4 de docs/process/ATUALIZACAO_PRECOS.md." if done else ""))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Confere os preços cadastrados antes que vençam.")
    commands = parser.add_subparsers(dest="command", required=True)
    listing = commands.add_parser("listar", help="mostra o que vence primeiro")
    listing.set_defaults(run=command_list)
    check = commands.add_parser("conferir", help="pergunta o preço de cada oferta e grava")
    check.add_argument("--abrir", action="store_true", help="abre cada anúncio no navegador")
    check.add_argument("--peca", action="append", help="só esta peça (pode repetir)")
    check.set_defaults(run=command_check)
    for command in (listing, check):
        command.add_argument("--todas", action="store_true", help="inclui ofertas fora dos PCs recomendados")
    args = parser.parse_args(argv)
    if getattr(args, "peca", None):
        args.todas = True
    args.run(args)


if __name__ == "__main__":
    sys.exit(main())
