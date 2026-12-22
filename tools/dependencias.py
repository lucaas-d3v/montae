#!/usr/bin/env python3
"""Diz se há alerta de segurança que dá para resolver agora nas dependências do site e da API.

    cargo install cargo-audit --locked    # uma vez
    python3 tools/dependencias.py

Pede ação só quando já existe versão corrigida e o alerta é:
- do site publicado: alto ou crítico;
- das ferramentas de desenvolvimento do frontend: crítico;
- da API: qualquer vulnerabilidade do banco RustSec.

O resto aparece no relatório, sem pedir ação. Saída: 0 em dia, 10 há o que atualizar, outro código é falha da consulta.
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ACTION = 10
SEVERITY = {"high": "alto", "critical": "crítico"}


def run_json(command, cwd, key):
    """As duas ferramentas saem com código 1 quando acham alerta; o que prova que a consulta deu certo é o relatório."""
    result = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    try:
        report = json.loads(result.stdout)
    except json.JSONDecodeError:
        report = None
    if not isinstance(report, dict) or key not in report:
        raise RuntimeError(f"{' '.join(command)} não respondeu:\n{(result.stderr or result.stdout).strip()}")
    return report


def npm_alerts(full, production):
    """Um alerta por falha publicada. Pacote que só depende de outro com falha não se repete."""
    alerts = []
    for name, package in full["vulnerabilities"].items():
        published = name in production["vulnerabilities"]
        for advisory in package["via"]:
            if not isinstance(advisory, dict) or advisory["severity"] not in SEVERITY:
                continue
            if not published and advisory["severity"] != "critical":
                continue
            alerts.append({
                "where": "site publicado" if published else "ferramenta de desenvolvimento",
                "package": name,
                "severity": SEVERITY[advisory["severity"]],
                "title": advisory["title"],
                "url": advisory["url"],
                "fix": "`npm audit fix` em `frontend/`" if package["fixAvailable"] else None,
            })
    return alerts


def cargo_alerts(report):
    return [{
        "where": "API",
        "package": f"{item['package']['name']} {item['package']['version']}",
        "severity": "RustSec",
        "title": item["advisory"]["title"],
        "url": f"https://rustsec.org/advisories/{item['advisory']['id']}",
        "fix": f"`cargo update -p {item['package']['name']}` em `backend/`, até {' ou '.join(item['versions']['patched'])}"
        if item["versions"]["patched"] else None,
    } for item in report["vulnerabilities"]["list"]]


def render(alerts):
    lines = []
    for title, chosen in (("Dá para corrigir agora", [a for a in alerts if a["fix"]]),
                          ("Ainda sem versão corrigida", [a for a in alerts if not a["fix"]])):
        if chosen:
            lines += [f"### {title}", ""]
            lines += [f"- **{a['package']}** ({a['where']}, {a['severity']}): [{a['title']}]({a['url']})"
                      + (f". Correção: {a['fix']}." if a["fix"] else ".") for a in chosen]
            lines.append("")
    return "\n".join(lines) or "Nenhum alerta que peça ação.\n"


def main():
    audit = ["npm", "audit", "--json", "--package-lock-only"]
    frontend = ROOT / "frontend"
    try:
        alerts = npm_alerts(run_json(audit, frontend, "vulnerabilities"),
                            run_json([*audit, "--omit=dev"], frontend, "vulnerabilities"))
        alerts += cargo_alerts(run_json(["cargo", "audit", "--json"], ROOT / "backend", "vulnerabilities"))
    except (OSError, RuntimeError) as error:
        print(error, file=sys.stderr)
        return 2
    print(render(alerts), end="")
    return ACTION if any(alert["fix"] for alert in alerts) else 0


if __name__ == "__main__":
    sys.exit(main())
