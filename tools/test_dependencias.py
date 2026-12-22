"""Testes de tools/dependencias.py, com o formato real das respostas de `npm audit` e `cargo audit`."""

import contextlib
import io
import json
import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dependencias  # noqa: E402


def npm(name, severity, fix=True, advisory="GHSA-teste"):
    via = {"title": f"Falha em {name}", "url": f"https://github.com/advisories/{advisory}", "severity": severity}
    return {name: {"name": name, "severity": severity, "via": [via], "fixAvailable": fix}}


def cargo(*patched):
    return [{"advisory": {"id": "RUSTSEC-2026-0001", "title": "Falha no servidor"},
             "package": {"name": "hyper", "version": "1.0.0"}, "versions": {"patched": list(patched)}}]


class Dependencias(unittest.TestCase):
    def run_main(self, production=None, dev=None, rust=(), broken=None):
        production = production or {}

        def fake(command, **_):
            if command[0] == "cargo":
                name, body = "cargo", {"vulnerabilities": {"list": list(rust)}}
            else:
                name = "npm"
                body = {"vulnerabilities": production if "--omit=dev" in command else {**production, **(dev or {})}}
            if broken == name:
                body = {"message": "ECONNREFUSED", "error": {}}
            return subprocess.CompletedProcess(command, 1, json.dumps(body), "")

        out = io.StringIO()
        with mock.patch.object(dependencias.subprocess, "run", fake), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            return dependencias.main(), out.getvalue()

    def test_sem_alerta(self):
        self.assertEqual(self.run_main()[0], 0)

    def test_alerta_alto_do_site_com_correcao_pede_acao_uma_vez(self):
        # O caso real do react-router: o pacote com a falha e o que só depende dele.
        packages = npm("react-router", "high")
        packages["react-router-dom"] = {"severity": "high", "via": ["react-router"], "fixAvailable": True}
        code, text = self.run_main(packages)
        self.assertEqual(code, dependencias.ACTION)
        self.assertIn("**react-router** (site publicado, alto)", text)
        self.assertNotIn("react-router-dom", text)

    def test_alerta_sem_correcao_aparece_mas_nao_pede_acao(self):
        code, text = self.run_main(npm("react", "critical", fix=False), rust=cargo())
        self.assertEqual(code, 0)
        self.assertIn("Ainda sem versão corrigida", text)
        self.assertIn("hyper 1.0.0", text)

    def test_ferramenta_de_desenvolvimento_so_quando_critico(self):
        self.assertEqual(self.run_main(dev=npm("parse5", "high"))[0], 0)
        code, text = self.run_main(dev=npm("vite", "critical"))
        self.assertEqual(code, dependencias.ACTION)
        self.assertIn("**vite** (ferramenta de desenvolvimento, crítico)", text)

    def test_alerta_moderado_nao_incomoda(self):
        self.assertEqual(self.run_main(npm("react", "moderate"))[0], 0)

    def test_api_com_correcao_pede_acao(self):
        code, text = self.run_main(rust=cargo(">=1.0.1"))
        self.assertEqual(code, dependencias.ACTION)
        self.assertIn(">=1.0.1", text)

    def test_consulta_que_falhou_nunca_vira_em_dia(self):
        for tool in ("npm", "cargo"):
            code, text = self.run_main(broken=tool)
            self.assertNotIn(code, (0, dependencias.ACTION))
            self.assertIn("não respondeu", text)


if __name__ == "__main__":
    unittest.main()
