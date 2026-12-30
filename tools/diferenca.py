#!/usr/bin/env python3
"""Compara dois guides.json e diz, em texto, o que muda nos PCs recomendados.

    python3 tools/diferenca.py antes.json depois.json

Sai com 1 se algum orçamento ficou sem PC: aí uma pessoa precisa olhar antes de publicar. Total que mudou mais de 25% só é
marcado, porque uma peça esgotada troca o PC inteiro, e segurar os preços certos por isso deixaria o site velho.
"""

import json
import sys
from pathlib import Path

from ofertas import brl

BIG_TOTAL_CHANGE = 0.25


def builds(guides):
    return {budget["budgetCents"]: budget.get("build") for budget in guides["budgets"]}


def main(argv):
    before, after = (builds(json.loads(Path(name).read_text(encoding="utf-8"))) for name in argv)
    lines, stop = [], False
    for budget, old in before.items():
        new, label = after.get(budget), f"- Até {brl(budget)}"
        if not new:
            stop = stop or bool(old)
            lines.append(f"{label}: **ficou sem PC**." if old else f"{label}: continua sem PC.")
            continue
        if not old:
            lines.append(f"{label}: agora tem PC, por {brl(new['totalCents'])}.")
            continue
        old_ids, new_ids = ({part["name"] for part in [*build["parts"], *filter(None, [build.get("kit")])]} for build in (old, new))
        swap = f" Saiu: {', '.join(sorted(old_ids - new_ids))}. Entrou: {', '.join(sorted(new_ids - old_ids))}." if old_ids != new_ids else ""
        if old["totalCents"] == new["totalCents"] and not swap:
            continue
        big = abs(new["totalCents"] - old["totalCents"]) > old["totalCents"] * BIG_TOTAL_CHANGE
        lines.append(f"{label}: {brl(old['totalCents'])} -> {brl(new['totalCents'])}{' (**mudou muito**)' if big else ''}.{swap}")
    print("PCs recomendados nos guias:\n" + ("\n".join(lines) or "- nada mudou."))
    return int(stop)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
