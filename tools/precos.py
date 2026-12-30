#!/usr/bin/env python3
"""Confere os preços cadastrados, começando pelos que vencem primeiro.

    python3 tools/precos.py listar             # o que vence e quando
    python3 tools/precos.py conferir --abrir   # abre cada anúncio e pergunta o preço
    python3 tools/precos.py conferir --todas   # inclui peças fora dos PCs recomendados
    python3 tools/precos.py aplicar lote.json  # grava várias conferências de uma vez

O lote é uma lista como [{"id": "gpu-x-kabum", "visto_em": "2026-12-23T00:02:00Z", "preco": "10x129,41", "pix": "1.099,99"}].
"visto_em" é quando a página foi vista, e não a hora de agora: uma cópia guardada vale pela data dela. Sem "preco" e "pix",
os valores continuam; "pix": "0" diz que a loja não mostra; "esgotado": true tira a oferta das recomendações. "vendedor" só
aparece quando mudou, e vazio quer dizer a própria loja. `tools/kabum.py` monta o lote da KaBuM! sozinho.

Preço com 30 dias não entra em recomendação. Só confirme o que você viu na página. Guia: docs/process/ATUALIZACAO_PRECOS.md.
"""

import argparse
import datetime as dt
import json
import re
import sys
import webbrowser
from pathlib import Path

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
    used = {part["priceId"].removesuffix("-x2") for budget in guides["budgets"] for part in [*budget["build"]["parts"], *filter(None, [budget["build"].get("kit")])]}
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


def change_seller(price, seller):
    """Vazio quer dizer a própria loja."""
    kept = [part.strip().rstrip(".") for part in price.get("note", "").split("; ") if not re.search(r"vendedor no marketplace|vendido por", part, re.I)]
    who = f"vendedor no marketplace: {seller}" if seller else f"vendido por {price['store']}"
    price["note"] = "; ".join([part for part in kept if part] + [who]) + "."
    price["sold_by"] = "partner" if seller else "store"
    price["source"] = f"{price['store']} - página do produto (" + ("marketplace; " if seller else "") + "preço regular exibido)"
    if seller:
        price["seller"] = seller
    else:
        price.pop("seller", None)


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


def apply_entry(price, entry, now):
    """Muda a oferta ou levanta ValueError com o motivo, sem tocar em nada."""
    if set(entry) - {"id", "visto_em", "preco", "pix", "esgotado", "mudou_muito", "vendedor"}:
        raise ValueError(f"campo desconhecido: {sorted(entry)}")
    seen = dt.datetime.fromisoformat(entry["visto_em"].replace("Z", "+00:00"))
    if seen.tzinfo is None or seen > now:
        raise ValueError("a data precisa ter fuso e não pode estar no futuro")
    if seen <= dt.datetime.fromisoformat(price["observed_at"].replace("Z", "+00:00")):
        raise ValueError(f"o registro atual é mais novo ({price['observed_at']})")
    if price.get("import_tax_cents") is not None or "amazon" in price["store"].lower():
        raise ValueError("oferta importada ou da Amazon não é atualizada por aqui")
    old, old_pix = price["price_cents"], price.get("pix_price_cents")
    cents = parse_price(entry["preco"]) if "preco" in entry else old
    pix = old_pix if "pix" not in entry else None if entry["pix"] == "0" else parse_price(entry["pix"])
    if pix is not None and pix > cents:
        raise ValueError(f"o PIX ({brl(pix)}) ficou maior que o preço normal ({brl(cents)})")
    pairs = [(old, cents)] + ([(old_pix, pix)] if old_pix and pix else [])
    if any(abs(new - before) > before * BIG_CHANGE for before, new in pairs) and entry.get("mudou_muito") is not True:
        raise ValueError(f"mudou mais de {BIG_CHANGE:.0%}: confira e use \"mudou_muito\": true")
    before = describe(price)
    renew(price, cents, pix, not entry.get("esgotado", False), entry["visto_em"])
    if "vendedor" in entry:
        change_seller(price, entry["vendedor"])
    return f"{before} -> {describe(price)}" if before != describe(price) else "igual"


def command_apply(args):
    catalog = load(ofertas.CATALOG)
    by_id = {price["id"]: price for price in catalog["prices"]}
    now = dt.datetime.now(dt.timezone.utc)
    errors, done = [], 0
    for entry in load(args.arquivo):
        try:
            if entry.get("id") not in by_id:
                raise ValueError("oferta não está no catálogo")
            print(f"{entry['id']}: {apply_entry(by_id[entry['id']], entry, now)}")
            catalog["updated_at"] = max(catalog["updated_at"], entry["visto_em"])
            done += 1
        except (KeyError, ValueError, ArithmeticError) as error:
            errors.append(f"{entry.get('id')}: {error}")
    if errors:
        # Um lote com erro não grava nada: meio lote aplicado é difícil de conferir depois.
        sys.exit("Nada foi gravado.\n" + "\n".join(errors))
    ofertas.CATALOG.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{done} ofertas conferidas. Agora siga o passo 4 de docs/process/ATUALIZACAO_PRECOS.md.")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Confere os preços cadastrados antes que vençam.")
    commands = parser.add_subparsers(dest="command", required=True)
    listing = commands.add_parser("listar", help="mostra o que vence primeiro")
    listing.set_defaults(run=command_list)
    check = commands.add_parser("conferir", help="pergunta o preço de cada oferta e grava")
    check.add_argument("--abrir", action="store_true", help="abre cada anúncio no navegador")
    check.add_argument("--peca", action="append", help="só esta peça (pode repetir)")
    check.set_defaults(run=command_check)
    batch = commands.add_parser("aplicar", help="grava um arquivo com várias conferências")
    batch.add_argument("arquivo", type=Path)
    batch.set_defaults(run=command_apply)
    for command in (listing, check):
        command.add_argument("--todas", action="store_true", help="inclui ofertas fora dos PCs recomendados")
    args = parser.parse_args(argv)
    if getattr(args, "peca", None):
        args.todas = True
    args.run(args)


if __name__ == "__main__":
    sys.exit(main())
