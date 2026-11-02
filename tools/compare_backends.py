#!/usr/bin/env python3
# ruff: noqa: E501, RUF001, RUF005  (corpus de teste: linhas longas e caracteres ambíguos de propósito)
"""Compara os backends Python e Rust e gera as fixtures douradas dos testes Rust.

Ferramenta de desenvolvimento: não faz parte do runtime. Sobe os dois servidores com os mesmos
catálogos, envia as mesmas requisições e compara status, headers relevantes e os bytes do corpo.

    .venv/bin/python tools/compare_backends.py                  # comparação completa
    .venv/bin/python tools/compare_backends.py --write-fixtures # regenera backend/tests/fixtures
    .venv/bin/python tools/compare_backends.py --bench          # medição de desempenho

Requer `.venv` com as dependências Python e `cargo build --release --manifest-path backend/Cargo.toml`.
"""

from __future__ import annotations

import argparse
import datetime as dt
import http.client
import json
import os
import random
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parents[1]
RUST_BIN = ROOT / "backend" / "target" / "release" / "montador-backend"
UVICORN = ROOT / ".venv" / "bin" / "uvicorn"
FIXTURES = ROOT / "backend" / "tests" / "fixtures"
SEED = 20261031

R = "/api/v1/mount/recommend"
JSON = {"content-type": "application/json"}
COMPARED_HEADERS = {
    "content-type",
    "content-length",
    "allow",
    "location",
    "vary",
    "access-control-allow-origin",
    "access-control-allow-credentials",
    "access-control-allow-methods",
    "access-control-allow-headers",
    "access-control-max-age",
}


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class Server:
    def __init__(self, kind: str, catalog: str, binary: Path | None = None) -> None:
        self.kind = kind
        self.port = free_port()
        env = {**os.environ, "MONTADOR_CATALOG_PATH": catalog, "RUST_LOG": "warn"}
        if kind == "python":
            cmd = [
                str(UVICORN),
                "app.main:app",
                "--host",
                "127.0.0.1",
                "--port",
                str(self.port),
                "--log-level",
                "warning",
            ]
        else:
            env["MONTADOR_HOST"] = "127.0.0.1"
            env["MONTADOR_PORT"] = str(self.port)
            cmd = [str(binary or RUST_BIN)]
        started = time.perf_counter()
        self.process = subprocess.Popen(cmd, cwd=ROOT, env=env, stderr=subprocess.PIPE)
        deadline = started + 60
        while True:
            if self.process.poll() is not None:
                raise RuntimeError(f"{kind} terminou: {self.process.stderr.read().decode()}")
            try:
                # Sem catálogo, o /health do Rust responde 503: o servidor já está no ar.
                status, _, _ = request(self.port, "GET", "/health")
                if status in (200, 503):
                    break
            except OSError:
                pass
            if time.perf_counter() > deadline:
                raise RuntimeError(f"{kind} não iniciou")
            time.sleep(0.005)
        self.startup_seconds = time.perf_counter() - started

    def peak_rss_kb(self) -> int:
        status = Path(f"/proc/{self.process.pid}/status").read_text()
        return next(
            int(line.split()[1]) for line in status.splitlines() if line.startswith("VmHWM")
        )

    def stop(self) -> None:
        self.process.terminate()
        self.process.wait(timeout=10)
        self.process.stderr.close()


def request(port, method, path, headers=None, body=None):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=120)
    try:
        send_headers = {"Host": "testhost:1234", **(headers or {})}
        connection.request(method, path, body=body, headers=send_headers)
        response = connection.getresponse()
        data = response.read()
        return response.status, {k.lower(): v for k, v in response.getheaders()}, data
    finally:
        connection.close()


def normalized_headers(headers):
    result = {}
    for name in COMPARED_HEADERS:
        if name in headers:
            value = headers[name]
            if name == "allow":
                value = ", ".join(sorted(part.strip() for part in value.split(",")))
            result[name] = value
    return result


# ---------------------------------------------------------------------------- catálogos de teste


def component(id_, type_, **extra):
    return {"id": id_, "component_type": type_, "name": extra.pop("name", id_), **extra}


def price(id_, cents, *, currency="BRL", observed=None, in_stock=True, **extra):
    """Disponível por padrão: só o Rust usa o estoque na elegibilidade (docs/MIGRATION_RUST.md)."""
    return {
        "component_id": id_,
        "store": "Loja ção",
        "price_cents": cents,
        "currency": currency,
        "observed_at": observed or FRESH,
        "source": "teste",
        "in_stock": in_stock,
        **extra,
    }


NOW = dt.datetime.now(dt.UTC).replace(microsecond=0)
FRESH = (NOW - dt.timedelta(days=1)).isoformat().replace("+00:00", "Z")
STALE = "2020-01-01T00:00:00-03:00"
ALMOST = (NOW - dt.timedelta(days=29, hours=23)).isoformat()


def mixed_catalog():
    """Um catálogo pequeno que percorre todos os estados do motor."""

    cpu = {"platform": "amd_am5", "socket": "AM5"}
    mb = {"platform": "amd_am5", "socket": "AM5"}
    good_mb = {
        "ram_type": "DDR5",
        "ram_slots": "4",
        "form_factor": "ATX",
        "ecc_support": "unbuffered",
    }
    components = [
        component("cpu-ok", "cpu", **cpu, specs={"tdp_watts": "65", "integrated_graphics": "yes"}),
        component(
            "cpu-igpu-no", "cpu", **cpu, specs={"tdp_watts": " 1_0_5 ", "integrated_graphics": "No"}
        ),
        component("cpu-sem-tdp", "cpu", **cpu, specs={"integrated_graphics": "N/A"}),
        component(
            "cpu-plataforma",
            "cpu",
            platform="amd_am5",
            specs={"power_draw_watts": "+90", "igpu": "yes"},
        ),
        component(
            "cpu-desconhecida", "cpu", specs={"consumption_watts": "abc", "graphics": "talvez"}
        ),
        component(
            "cpu-am4",
            "cpu",
            platform="amd_am4",
            socket="AM4",
            specs={"tdp_watts": "65", "integrated_graphics": "SIM"},
        ),
        component(
            "cpu-200w", "cpu", **cpu, specs={"tdp_watts": "200", "integrated_graphics": "true"}
        ),
        component("mb-ok", "motherboard", **mb, specs=good_mb, brand="Marcá", notes="nota çã"),
        component(
            "mb-conflito",
            "motherboard",
            **mb,
            specs={**good_mb, "form_factor": "Micro-ATX"},
            spec_conflicts=["título diverge", "FAQ diverge"],
        ),
        component("mb-sem-ram", "motherboard", **mb, specs={"form_factor": "mATX"}),
        component(
            "mb-itx",
            "motherboard",
            **mb,
            specs={
                "memory_type": "ddr5",
                "memory_slots": "many",
                "form_factor": "Mini-ITX",
                "ecc_support": "registered_and_unbuffered",
            },
        ),
        component("mb-sem-ff", "motherboard", **mb, specs={"ram_type": "DDR5", "ram_slots": "0"}),
        component(
            "ram-ok",
            "ram",
            specs={"ram_type": "ddr5", "power_draw_watts": "7"},
            image_url="/img/x.jpg",
            image_source_url="https://example.test/x",
            image_verified_at="2026-10-27",
        ),
        component("ram-sem-tipo", "ram"),
        component("ram-ecc", "ram", specs={"type": "DDR5", "ecc_type": "RDIMM"}),
        component("ram-ddr4", "ram", specs={"ram_type": "DDR4"}),
        component("st-ok", "storage", specs={"interface": "NVMe"}),
        component("st-sem-preco", "storage", specs={"consumption_watts": "4"}),
        component(
            "gpu-ok",
            "gpu",
            specs={"interface": "PCIe 4.0 x16", "tdp_watts": "75"},
            image_url="https://example.test/g.png",
        ),
        component("gpu-extra", "gpu", specs={"interface": "AGP"}),
        component("psu-ok", "psu", specs={"wattage": "650"}),
        component("psu-fraca", "psu", specs={"wattage": "120"}),
        component("psu-sem", "psu"),
        component("psu-invalida", "psu", specs={"power_watts": "muito"}),
        component("psu-usd", "psu", specs={"watts": "800"}),
        component(
            "cooler-ok",
            "cooler",
            specs={
                "socket": "Intel 2066 / 2011-V3 / LGA 1200; AMD AM4 | AM5",
                "cooling_capacity_watts": "150",
            },
        ),
        component("cooler-fraco", "cooler", socket="AM5", specs={"cooling_capacity_watts": "90"}),
        component("cooler-sem", "cooler"),
        component("cooler-am4", "cooler", specs={"cpu_socket": "AM4"}),
        component("case-atx", "case", specs={"form_factor": "ATX, Micro-ATX"}),
        component("case-itx", "case", specs={"supported_form_factors": "Mini-ITX"}),
        component("case-sem", "case"),
        component("outro", "other", specs={"chave": "valor"}),
    ]
    prices = [
        price("cpu-ok", 100_000, url="https://example.test/a", in_stock=True, note="preço regular"),
        price("cpu-ok", 1, currency="USD"),
        price("cpu-ok", 50_000, store="Segunda"),
        price("cpu-igpu-no", 90_000),
        price("cpu-sem-tdp", 80_000, observed=STALE),
        price("cpu-plataforma", 70_000, observed=ALMOST),
        price("cpu-desconhecida", 123_456_789_012),
        price("cpu-am4", 60_000),
        price("cpu-200w", 150_000),
        price("mb-ok", 80_000),
        price("mb-conflito", 75_000),
        price("mb-sem-ram", 40_000),
        price("mb-itx", 41_000),
        price("mb-sem-ff", 42_000),
        price("ram-ok", 30_000),
        price("ram-sem-tipo", 10_000),
        price("ram-ecc", 20_000),
        price("ram-ddr4", 5_000),
        price("st-ok", 20_000),
        price("gpu-ok", 50_000),
        price("psu-ok", 25_000),
        price("psu-fraca", 5_000),
        price("psu-sem", 6_000),
        price("psu-invalida", 7_000),
        price("psu-usd", 8_000, currency="USD"),
        price("cooler-ok", 10_000),
        price("cooler-fraco", 3_000),
        price("cooler-sem", 4_000),
        price("cooler-am4", 2_000),
        price("case-atx", 15_000),
        price("case-itx", 11_000),
        price("case-sem", 12_000),
        # Fora das montagens: exercita a serialização de `in_stock: false` nos dois backends.
        price("outro", 1, currency="EUR", url="http://example.test/o", in_stock=False),
    ]
    return catalog_doc(components, prices)


def catalog_doc(components, prices):
    return {
        "format_version": 1,
        "updated_at": FRESH,
        "components": components,
        "prices": prices,
    }


def standard_build(currency="BRL"):
    components = [
        component(
            "cpu1",
            "cpu",
            platform="amd_am5",
            socket="AM5",
            specs={"tdp_watts": "120", "integrated_graphics": "yes"},
        ),
        component(
            "mb1",
            "motherboard",
            platform="amd_am5",
            socket="AM5",
            specs={"ram_type": "DDR5", "form_factor": "ATX"},
        ),
        component("ram1", "ram", specs={"ram_type": "DDR5"}),
        component("st1", "storage"),
        component("psu1", "psu", specs={"wattage": "650"}),
        component("cooler1", "cooler", socket="AM5"),
        component("case1", "case", specs={"form_factor": "ATX"}),
    ]
    prices = [price(item["id"], 12_345_678, currency=currency) for item in components]
    return catalog_doc(components, prices)


def incompatible_catalog():
    components = [
        component("cpu1", "cpu", socket="AM4", specs={"tdp_watts": "65"}),
        component(
            "cpu2", "cpu", socket="AM5", specs={"integrated_graphics": "yes", "tdp_watts": "400"}
        ),
        component(
            "mb1", "motherboard", socket="AM5", specs={"ram_type": "DDR5", "form_factor": "ATX"}
        ),
        component("ram1", "ram", specs={"ram_type": "DDR4"}),
        component("ram2", "ram", specs={"ram_type": "DDR5"}),
        component("st1", "storage"),
        component("psu1", "psu", specs={"wattage": "100"}),
        component("cooler1", "cooler", socket="AM5"),
        component("case1", "case", specs={"form_factor": "Mini-ITX"}),
        component("case2", "case", specs={"form_factor": "ATX"}),
    ]
    return catalog_doc(components, [])


def fault_catalogs():
    """Um defeito por catálogo: cobre cada regra de compatibilidade e os textos de rejeição."""

    def fault(component_id, specs=None, drop=(), extra=(), **fields):
        doc = standard_build()
        for item in doc["components"]:
            if item["id"] == component_id:
                item.update(fields)
                if specs is not None:
                    item["specs"] = specs
        doc["components"] = [c for c in doc["components"] if c["id"] not in drop] + list(extra)
        doc["prices"] = [p for p in doc["prices"] if p["component_id"] not in drop]
        return doc

    no_igpu = {"tdp_watts": "120", "integrated_graphics": "no"}
    board = {"ram_type": "DDR5", "form_factor": "ATX"}
    ecc_refused = fault("mb1", {**board, "ecc_support": "unbuffered"})
    for item in ecc_refused["components"]:
        if item["id"] == "ram1":
            item["specs"] = {"ram_type": "ddr5", "ecc": "RDIMM"}
    weak_unknown = fault("psu1", {"wattage": "10"})
    for item in weak_unknown["components"]:
        if item["id"] == "cpu1":
            item["specs"] = {"integrated_graphics": "yes"}
    return {
        "gpu-sem-interface": fault(
            "cpu1", no_igpu, extra=[component("gpu1", "gpu", specs={"tdp_watts": "75"})]
        ),
        "gpu-agp": fault(
            "cpu1", no_igpu, extra=[component("gpu1", "gpu", specs={"bus": "AGP 8x"})]
        ),
        "gpu-ausente": fault("cpu1", no_igpu),
        "gpu-sem-tdp": fault(
            "cpu1",
            no_igpu,
            extra=[component("gpu1", "gpu", specs={"pcie_version": "PCI Express 4.0"})],
        ),
        "ecc-sem-suporte": fault("ram1", {"ram_type": "DDR5", "ecc_type": "Reg-ECC"}),
        "ecc-recusada": ecc_refused,
        "slots-excedidos": fault("mb1", {**board, "ram_slots": "0"}),
        "cooler-fraco": fault("cooler1", {"cooling_capacity_watts": "90"}),
        "cooler-outro-socket": fault("cooler1", {"sockets": "LGA1700"}, socket=None),
        "gabinete-pequeno": fault("case1", {"form_factor": "Mini-ITX"}),
        "fonte-fraca": fault("psu1", {"wattage": "10"}),
        "fonte-fraca-sem-tdp": weak_unknown,
        "socket-divergente": fault("cpu1", socket="AM4"),
        "plataforma-divergente": fault("cpu1", socket=None, platform="amd_am4"),
    }


def scenarios(tmp: Path):
    def write(name, doc):
        path = tmp / f"{name}.json"
        path.write_text(json.dumps(doc, ensure_ascii=False), encoding="utf-8")
        return str(path)

    without_psu = standard_build()
    without_psu["components"] = [
        c for c in without_psu["components"] if c["component_type"] != "psu"
    ]
    without_psu["prices"] = [p for p in without_psu["prices"] if p["component_id"] != "psu1"]
    # Só o Rust usa o estoque na elegibilidade; o resto do catálogo real segue comparável.
    real = json.loads((ROOT / "data" / "catalog.json").read_text(encoding="utf-8"))
    for record in real["prices"]:
        record["in_stock"] = True
    return {
        "real": write("real", real),
        "mixed": write("mixed", mixed_catalog()),
        "empty": write("empty", catalog_doc([], [])),
        "missing": str(tmp / "nao-existe.json"),
        "usd": write("usd", standard_build("USD")),
        "brl": write("brl", standard_build()),
        "incompatible": write("incompatible", incompatible_catalog()),
        "without-psu": write("without_psu", without_psu),
        **{name: write(name, doc) for name, doc in fault_catalogs().items()},
    }


# --------------------------------------------------------------------------------- casos de teste


def post(body, query="", headers=None):
    if isinstance(body, (dict, list)):
        body = json.dumps(body).encode()
    return ("POST", R + query, JSON if headers is None else headers, body)


def validation_cases():
    bodies = [
        b"",
        b"{",
        b"}",
        b"{}",
        b"[",
        b"]",
        b"[1]",
        b"[1,",
        b"[1,]",
        b'{"a":1,}',
        b'{"a":1,',
        b"null",
        b"1",
        b"-",
        b"-1",
        b"1.5",
        b"1e5",
        b"1e",
        b"1.",
        b"01",
        b"true",
        b"tru",
        b"nul",
        b"NaN",
        b"Infinity",
        b"-Infinity",
        b"-Inf",
        b'"',
        b'"a',
        b'"a"',
        b'"\\',
        b'"\\x"',
        b'"\\u12"',
        b'"\\u12G4"',
        b'"\\u1234',
        b'"\\u123',
        b'"\\u',
        b'"\\u1234"',
        b'"\\ud83d',
        b'"\\ud83d\\',
        b'"\\ud83d\\u',
        b'"\\ud83d\\ude0',
        b'"\\ud83d\\ude00',
        b'"\\ud83d\\ude00"',
        b'"\\ud83d\\uzzzz"',
        b'"\\ud83d\\u0041"',
        b'"\\ud83d\\u004',
        b'"\\ud83dx',
        b'"\\ud83dxxxxxx"',
        b'"\\uD83D\\uDE00"',
        b'{"budget_cents":-1,"x":"\\ud83d\\u0041\\ud83d\\ude00"}',
        b"1.5.2",
        b"1e+",
        b"1e-",
        b"1E5",
        b"-0.0",
        b"-0",
        b"0.0e0",
        b"1.5e",
        b'"\\/"',
        b"tru\xc3\xa9",
        b"nulll",
        b"truex",
        b"\xc3\xa9",
        b'{"\xc3\xa9"',
        b'["\xc3\xa9",',
        b"NaNx",
        b"Infinit",
        b"-Infinit",
        b"-Infinityx",
        b'"\x01"',
        b"   ",
        b"\n\t ",
        b"{ }",
        b"[ ]",
        b"[] []",
        b"{} x",
        b'{"a"',
        b'{"a":',
        b'{"a":}',
        b'{"a" 1}',
        b'{"a":1 "b":2}',
        b"{a:1}",
        b"{'a':1}",
        b"[1 2]",
        b"\xff",
        b"\xef\xbb\xbf{}",
        b"\xef\xbb\xbf",
        '{"budget_cents":1}'.encode("utf-16"),
        '{"budget_cents":1}'.encode("utf-16-le"),
        '{"budget_cents":1}'.encode("utf-16-be"),
        '{"budget_cents":1}'.encode("utf-32"),
        '{"budget_cents":1}'.encode("utf-32-le"),
        '{"budget_cents":1}'.encode("utf-32-be"),
        b'{"budget_cents":1' + b"0" * 4299 + b"}",
        b'{"budget_cents":1' + b"0" * 4300 + b"}",
        b'{"budget_cents":-1' + b"0" * 30 + b"}",
        b'{"budget_cents":1' + b"0" * 40 + b"}",
        b'{"budget_cents":-0}',
        b'{"budget_cents":1,"budget_cents":-1}',
        b'{"budget_cents":-1,"budget_cents":1}',
        '{"budget_cents":-1,"x":"é\\u00e9\\n\\t\\"\\\\\\/\\b\\f\\r\\u0001\\ud83d\\ude00","é":1}'.encode(),
        b'{"budget_cents":1,"z":1,"a":2,"z":3}',
    ]
    values = [
        None,
        True,
        False,
        0,
        1,
        -1,
        1.0,
        -1.5,
        1e16,
        1e15,
        1e-5,
        0.0001,
        -0.0,
        1.5e300,
        "",
        " ",
        "a",
        "1",
        "BRL",
        "brl",
        "USD",
        "EUR",
        [],
        [1],
        [""],
        [" "],
        ["\u00a0"],
        ["\x1c"],
        ["a"],
        ["a", ""],
        [1, " "],
        ["a", 2, None],
        {},
        {"a": 1},
        [[1]],
        [{"b": []}],
        'é\n"',
    ]
    for field in ("budget_cents", "currency", "must_use_existing", "prefer_lower_price", "extra"):
        for value in values:
            payload = {"budget_cents": 1000, field: value}
            bodies.append(json.dumps(payload, ensure_ascii=False).encode())
    bodies.append(
        json.dumps(
            {
                "a": 1,
                "b": [1.5, None],
                "budget_cents": "x",
                "currency": 1,
                "must_use_existing": 3,
                "prefer_lower_price": "y",
            }
        ).encode()
    )
    bodies.append(json.dumps({"currency": "x"}).encode())
    cases = [post(body) for body in bodies]

    for content_type in [
        None,
        "",
        "text/plain",
        "application/xml",
        "application/json; charset=utf-8",
        "APPLICATION/JSON",
        " application/json ",
        "application/vnd.api+json",
        "application/json/x",
        "application",
        "text/json",
        "multipart/form-data",
        "application/x-www-form-urlencoded",
        "application/JSON;x=1",
    ]:
        headers = {} if content_type is None else {"content-type": content_type}
        for body in (b'{"budget_cents":-1}', b'it\'s "q" \\ \x00\xff\t\n\r', b"it's", b""):
            cases.append(post(body, headers=headers))

    query_values = [
        "0",
        "1",
        "2",
        "101",
        "100",
        "-1",
        "-0",
        "+1",
        "+0",
        "00",
        "007",
        "1.0",
        "1.00",
        "1.",
        ".0",
        ".",
        "1.5",
        "1.0.0",
        "",
        "%20",
        "%201",
        "1%20",
        "%201%20",
        "%091",
        "1%0A",
        "1_0",
        "1__0",
        "_1",
        "1_",
        "1_000",
        "+1_0",
        "0x1",
        "1e1",
        "abc",
        "inf",
        "nan",
        "%D9%A3",
        "%EF%BC%91",
        "99999999999999999",
        "9999999999999999999",
        "99999999999999999999999",
        "-99999999999999999999999",
        "1" + "0" * 4299,
        "1" + "0" * 4300,
        "+",
        "-",
        "++1",
        "1+",
        "a%20b",
        "+1.0",
        "-1.0",
        "1,0",
        "%C2%A01",
        "%E3%80%801",
        "1%1C",
        "%FF",
        "0.0",
        "00.00",
        "1.0%20",
        "%201.0",
        "1_0.0",
        "0_1",
        "000_1",
    ]
    valid = {"budget_cents": 1000}
    for name in ("config_page", "config_page_size", "review_page", "review_page_size"):
        for value in query_values:
            cases.append(post(valid, f"?{name}={value}"))
    for query in [
        "?config_page=0&review_page=0&config_page_size=0&review_page_size=101",
        "?config_page=2&config_page=x",
        "?config_page=x&config_page=2",
        "?config_page",
        "?config_page&review_page=2",
        "?&&&",
        "?a=b",
        "?config+page=1",
        "?config%5Fpage=0",
        "?review_page=1;config_page=0",
        "?review_page=%zz",
        "?config_page=%2",
    ]:
        cases.append(post(valid, query))
        cases.append(post({"budget_cents": -1, "extra": 1}, query))
    cases.append(post(b"{", "?config_page=0"))
    cases.append(post(b"", "?config_page=0"))
    return cases


def http_cases():
    cases = []
    paths = [
        "/health",
        "/health/",
        "/health//",
        "/health?x=1",
        "/health/?a=1&b=%20c",
        "/he%61lth",
        "/health%2F",
        "/",
        "//",
        "/nada",
        "/nada/",
        "/api/v1",
        "/api/v1/",
        "/HEALTH",
        "/api/v1/catalog/components",
        "/api/v1/catalog/components/",
        R,
        R + "/",
        "/api/v1/mount/compare",
        "/api/v1/mount/compare/",
        "/openapi.json",
        "/openapi.json/",
        "/docs",
        "/docs/",
        "/redoc",
        "/redoc/",
        "/docs/oauth2-redirect",
        "/docs/oauth2-redirect/",
    ]
    for path in paths:
        for method in ("GET", "HEAD", "POST", "PUT", "DELETE", "PATCH", "OPTIONS"):
            if path.startswith(R) and method == "POST":
                continue
            cases.append((method, path, {}, None))
    origins = [
        "http://localhost:5173",
        "http://127.0.0.1:5173",
        "http://localhost:4173",
        "http://127.0.0.1:4173",
        "http://evil.test",
        "null",
        "HTTP://LOCALHOST:5173",
        "http://localhost:5173/",
    ]
    for origin in origins:
        for path in ("/health", "/nada", "/api/v1/mount/compare", R):
            cases.append(("GET", path, {"origin": origin}, None))
            cases.append(("OPTIONS", path, {"origin": origin}, None))
            cases.append(
                ("OPTIONS", path, {"origin": origin, "access-control-request-method": "POST"}, None)
            )
            cases.append(
                ("OPTIONS", path, {"origin": origin, "access-control-request-method": "post"}, None)
            )
            cases.append(
                (
                    "OPTIONS",
                    path,
                    {
                        "origin": origin,
                        "access-control-request-method": "QUERY",
                        "access-control-request-headers": "content-type, x-a",
                    },
                    None,
                )
            )
            cases.append(
                (
                    "OPTIONS",
                    path,
                    {
                        "origin": origin,
                        "access-control-request-method": "TRACE",
                        "access-control-request-private-network": "true",
                    },
                    None,
                )
            )
        cases.append(post({"budget_cents": -1}, headers={**JSON, "origin": origin}))
    cases.append(("OPTIONS", "/health", {"access-control-request-method": "GET"}, None))
    cases.append(("POST", "/api/v1/mount/compare", JSON, b'{"config_ids":["a"]}'))
    cases.append(("POST", "/api/v1/mount/compare?x=1", {"content-type": "text/plain"}, b"{"))
    return cases


def engine_cases():
    cases = []
    for budget in (0, 1, 100_000, 279_999, 280_000, 300_000, 1_000_000, 10**12, 10**40):
        for currency in ("BRL", "USD", "EUR"):
            cases.append(post({"budget_cents": budget, "currency": currency}))
    for query in [
        "?config_page_size=1",
        "?config_page=2&config_page_size=1",
        "?review_page=2&review_page_size=3",
        "?review_page=999999",
        "?review_page=99999999999999999999&config_page=99999999999999999999",
        "?review_page_size=100",
    ]:
        cases.append(post({"budget_cents": 500_000}, query))
    cases.append(post({"budget_cents": 500_000, "prefer_lower_price": False}))
    cases.append(post({"budget_cents": 500_000, "must_use_existing": ["cpu-ok"]}))
    cases.append(post({"budget_cents": 500_000, "must_use_existing": []}))
    cases.append(("GET", "/api/v1/catalog/components", {}, None))
    return cases


def fuzz_cases(rng: random.Random, count: int):
    bases = [
        '{"budget_cents": 300000, "currency": "BRL", "must_use_existing": [], "prefer_lower_price": true}',
        '{"budget_cents":1000,"must_use_existing":["a","b"],"x":{"y":[1,2.5,-3e2,null,false]}}',
        '[{"a":"\\u00e9\\n"},1.5e3,"str",true,null,-0]',
        '  {\n\t"budget_cents" : 1 ,\r\n "currency":"USD"\n}  ',
    ]
    alphabet = list('{}[]:,"\\/ \t\n-+.eE0123456789truefalsn') + [
        "NaN",
        "Infinity",
        "null",
        "\\u",
        "\\n",
        "é",
    ]
    cases = []
    for _ in range(count):
        text = list(rng.choice(bases))
        for _ in range(rng.randint(1, 3)):
            if not text:
                break
            index = rng.randrange(len(text))
            action = rng.randrange(4)
            if action == 0:
                del text[index]
            elif action == 1:
                text.insert(index, rng.choice(alphabet))
            elif action == 2:
                text[index] = rng.choice(alphabet)
            else:
                del text[index:]
        cases.append(post("".join(text).encode()))
    return cases


def real_cases():
    cases = [
        ("GET", "/api/v1/catalog/components", {}, None),
        ("GET", "/health", {}, None),
        ("GET", "/openapi.json", {}, None),
        ("GET", "/docs", {}, None),
        ("GET", "/redoc", {}, None),
        ("GET", "/docs/oauth2-redirect", {}, None),
    ]
    for budget in (100_000, 280_000, 300_000):
        cases.append(post({"budget_cents": budget, "currency": "BRL"}))
    cases.append(post({"budget_cents": 100_000}, "?review_page=2&review_page_size=100"))
    cases.append(post({"budget_cents": 300_000, "currency": "USD"}))
    return cases


# ------------------------------------------------------------------------------------- comparação


RUST_ONLY_FIELDS = {"unavailable_component_ids", "availability_unknown_component_ids"}


def without_rust_only_fields(value):
    if isinstance(value, dict):
        return {
            key: without_rust_only_fields(item)
            for key, item in value.items()
            if key not in RUST_ONLY_FIELDS
        }
    if isinstance(value, list):
        return [without_rust_only_fields(item) for item in value]
    return value


def json_or_none(data):
    try:
        return json.loads(data)
    except ValueError:
        return None


def known_deviation(case, py, rs):
    """Divergências documentadas em docs/MIGRATION_RUST.md."""

    body = case[3] or b""
    # Surrogato isolado: sem representação em `String`; o Python responde 500 ao ecoar o valor.
    if py[0] == 500 and rs[0] == 422 and b"\\ud" in body.lower():
        return "surrogato isolado"
    path = unquote(case[1]).split("?", 1)[0]
    if path == "/openapi.json":
        return "openapi do contrato da fase zero"
    rust_json = json_or_none(rs[2])
    if path == "/health" and isinstance(rust_json, dict) and "catalog_state" in rust_json:
        return "health com estado do catálogo e dos preços"
    # Campos só acrescentados: o resto da resposta continua igual ao do Python.
    if (
        py[0] == rs[0]
        and rust_json is not None
        and rust_json != json_or_none(py[2])
        and without_rust_only_fields(rust_json) == json_or_none(py[2])
    ):
        return "campos de disponibilidade"
    return None


def run_comparison(tmp: Path, fuzz: int) -> int:
    catalogs = scenarios(tmp)
    plan = {
        "mixed": validation_cases()
        + http_cases()
        + engine_cases()
        + fuzz_cases(random.Random(SEED), fuzz),
        "real": real_cases(),
        "empty": engine_cases()[:4] + [("GET", "/api/v1/catalog/components", {}, None)],
        "missing": engine_cases()[:4] + [("GET", "/api/v1/catalog/components", {}, None)],
        "usd": engine_cases(),
        "brl": engine_cases(),
        "incompatible": engine_cases()[:4],
        "without-psu": engine_cases()[:4],
        **{name: engine_cases()[:4] for name in fault_catalogs()},
    }
    total = 0
    deviations: dict[str, int] = {}
    mismatches: list[str] = []
    for name, cases in plan.items():
        python = Server("python", catalogs[name])
        rust = Server("rust", catalogs[name])
        try:
            for case in cases:
                method, path, headers, body = case
                py = request(python.port, method, path, headers, body)
                rs = request(rust.port, method, path, headers, body)
                total += 1
                same = (
                    py[0] == rs[0]
                    and normalized_headers(py[1]) == normalized_headers(rs[1])
                    and py[2] == rs[2]
                )
                if same:
                    continue
                reason = known_deviation(case, py, rs)
                if reason:
                    deviations[reason] = deviations.get(reason, 0) + 1
                    continue
                mismatches.append(
                    f"[{name}] {method} {path} headers={headers} body={(body or b'')[:200]!r}\n"
                    f"  py: {py[0]} {normalized_headers(py[1])}\n     {py[2][:600]!r}\n"
                    f"  rs: {rs[0]} {normalized_headers(rs[1])}\n     {rs[2][:600]!r}"
                )
        finally:
            python.stop()
            rust.stop()
        print(
            f"cenário {name}: {len(cases)} casos; divergências acumuladas: {len(mismatches)}",
            flush=True,
        )
    for item in mismatches[:40]:
        print(item)
    print(
        f"\ntotal: {total} casos, {len(mismatches)} divergências, desvios conhecidos: {deviations or 'nenhum'}"
    )
    return 1 if mismatches else 0


# --------------------------------------------------------------------------------------- fixtures


def write_fixtures(tmp: Path) -> int:
    catalogs = scenarios(tmp)
    python = Server("python", catalogs["empty"])
    entries = []
    try:
        for method, path, headers, body in validation_cases() + fuzz_cases(
            random.Random(SEED), 400
        ):
            status, _, data = request(python.port, method, path, headers, body)
            if status == 500:
                continue
            code = json.loads(data).get("error_code")
            if code not in {"VALIDATION_ERROR", "BAD_REQUEST"}:
                continue
            entries.append(
                {
                    "path": path,
                    "content_type": headers.get("content-type"),
                    "body_hex": (body or b"").hex(),
                    "status": status,
                    "response": data.decode(),
                }
            )
    finally:
        python.stop()
    FIXTURES.mkdir(parents=True, exist_ok=True)
    (FIXTURES / "validation_golden.json").write_text(
        json.dumps(entries, ensure_ascii=False, indent=0) + "\n", encoding="utf-8"
    )

    def dt_result(text):
        try:
            parsed = dt.datetime.fromisoformat(text)
        except ValueError:
            return {"input": text, "valid": False}
        aware = parsed.tzinfo is not None and parsed.utcoffset() is not None
        micros = None
        if aware:
            delta = parsed.astimezone(dt.UTC) - dt.datetime(1970, 1, 1, tzinfo=dt.UTC)
            micros = (delta.days * 86400 + delta.seconds) * 1_000_000 + delta.microseconds
        return {"input": text, "valid": True, "aware": aware, "utc_micros": micros}

    def int_result(text):
        try:
            value = int(text)
        except ValueError:
            return {"input": text, "value": None}
        return {"input": text, "value": value if 0 <= value < 2**64 else None}

    def url_result(text):
        try:
            parsed = urlparse(text)
        except ValueError:
            return {"input": text, "valid": False}
        return {"input": text, "valid": True, "scheme": parsed.scheme, "netloc": parsed.netloc}

    def date_result(text):
        try:
            return {"input": text, "valid": dt.date.fromisoformat(text).isoformat() == text}
        except ValueError:
            return {"input": text, "valid": False}

    datetimes = """2026-10-25T16:47:22+00:00|2026-10-25T16:47:22-03:00|2026-10-25 16:47:22+00:00|2026-10-25x16:47:22+00:00|2026-10-25é16:47:22+00:00|2026-10-25
20261025|20261025T164722+0000|2026-10-25T16|2026-10-25T16+00|2026-10-25T16:47+01:30|2026-10-25T1647+0130|2026-10-25T16:47:22.5+00:00|2026-10-25T16:47:22,5+00:00|2026-10-25T16:47:22.123456789+00:00
2026-10-25T16:47:22.+00:00|2026-10-25T16.5+00:00|2026-10-25T16:47.5+00:00|2026-10-25T16:47:60+00:00|2026-10-25T16:60:00+00:00|2026-10-25T25:00:00+00:00|2026-10-25T24:00:00+00:00|2026-10-25T24:00:01+00:00|2026-12-31T24:00:00-01:00
2026-02-29T00:00:00+00:00|2024-02-29T00:00:00+00:00|2026-13-01T00:00:00+00:00|2026-00-01T00:00:00+00:00|2026-01-32T00:00:00+00:00|0000-01-01T00:00:00+00:00|0001-01-01T00:00:00+00:00|9999-12-31T23:59:59+00:00
2026-W43|2026-W43-7|2026W43|2026W437|2026-W43T10:00:00+00:00|2026-W43-7T10:00:00+00:00|2026W43T10+00|2026W437T10+00|2026-W53-1T00:00+00:00|2020-W53-1T00:00+00:00|2026-W00-1T00:00+00:00|2026-W43-8T00:00+00:00|2026-W01-1T00:00+00:00|2021-W01-1T00:00+00:00
2026-10-25T16:47:22+24:00|2026-10-25T16:47:22+23:59|2026-10-25T16:47:22-23:59:59.999999|2026-10-25T16:47:22+00:00:30|2026-10-25T16:47:22+0000.5|2026-10-25T16:47:22+|2026-10-25T16:47:22+1|2026-10-25T16:47:22+00:0|2026-10-25T16:47:22 +00:00|2026-10-25T16:47:22+00:00
2026-10-25T16:47:22+00:00x|2026-10-25T|2026-10-25T1|2026-10-2|2026-1-25T00:00+00:00|abc|abcdefg|abcdefgh|2026/10/25T00:00+00:00|202610|2026101|2026-10|2026-W4|٢٠٢٦-10-25T00:00+00:00|2026-10-25T16:47:22.000001-00:01|2026-10-25T16:47+00:00:00.5|2026-10-25T16:47:22+00:00+00:00|2026-10-25T16:47:22-00:00|2026-W43-|2026-W43-7-|2026-W437|2026-W43-71|2026-10-25T16:47.+00:00|2026-10-25T16.+00:00|2026-10-25T16:47:22,+00:00|2026-10-25T16:47:22.|2026-10-25T16:47:22,|2026-10-25T16:47:22+00:00.|2026-10-25T16:47:22+00:00:00.|2026-10-25T16:47:22.1.+00:00|2026-10-25T164722.5+00:00|2026-10-25T1647.5+00:00|2026-10-25T16:4722+00:00|2026-10-25T1647:22+00:00|2026-10-25T16:47:22+0000:00|1969-12-31T23:59:59.999999+00:00|1900-03-01T00:00:00+00:00""".replace(
        "\n", "|"
    ).split("|")
    ints = [
        "0",
        "650",
        "-0",
        "+5",
        "-1",
        "  12  ",
        "\t7\n",
        "1_000",
        "1__0",
        "_1",
        "1_",
        "+",
        "-",
        "",
        " ",
        "abc",
        "1.5",
        "1e3",
        "0x10",
        "007",
        "\x1c5\x1f",
        "\u00a05",
        "18446744073709551615",
        "18446744073709551616",
        "+_1",
        "0_0",
        "- 1",
        "+-1",
        "\u00855",
        "\u20285",
        "\u30005\u3000",
        "5\x0b",
        "5\x0c",
    ]
    urls = [
        "https://example.test/a",
        "http://x",
        "HTTP://X/y",
        "ftp://x/y",
        "https:/x",
        "https:x",
        "//x/y",
        "/img/a.jpg",
        "img/a.jpg",
        "",
        " https://x",
        "\thttps://x",
        "ht\ntps://x",
        "https://",
        "https:///y",
        "https://[::1]/a",
        "https://[::1/a",
        "https://::1]/a",
        "1http://x",
        "a+b.c-d://x/y",
        "a_b://x",
        "https://x?y",
        "https://x#y",
        "é://x",
        ":",
        ":a",
        "HtTpS://Example.Test",
    ]
    dates = [
        "2026-10-27",
        "2026-02-29",
        "2024-02-29",
        "20261027",
        "2026-W43-2",
        "0000-01-01",
        "0001-01-01",
        "2026-13-01",
        "2026-1-1",
        "2026-10-27 ",
        "abc",
        "٢٠٢٦-10-27",
        "9999-12-31",
    ]
    floats = [
        0.0,
        -0.0,
        1.0,
        1.5,
        0.1,
        1e15,
        1e16,
        1.5e16,
        9999999999999998.0,
        1e22,
        1e100,
        1e-4,
        1e-5,
        1.5e-7,
        123456.789,
        5e-324,
        1.7976931348623157e308,
    ]
    semantics = {
        "datetime": [dt_result(text) for text in datetimes],
        "int": [int_result(text) for text in ints],
        "url": [url_result(text) for text in urls],
        "date": [date_result(text) for text in dates],
        "float_repr": [
            {
                "bits": hex(int.from_bytes(__import__("struct").pack(">d", f), "big")),
                "repr": repr(f),
            }
            for f in floats
        ],
        "casefold": [
            {"input": s, "output": s.casefold()}
            for s in ["DDR5", "ß", "ſ", "İ", "ΑΣ", "ﬁ", "Ǆ", "é", "É"]
        ],
        "strip": [
            {"input": s, "output": s.strip()}
            for s in [
                " a ",
                "\x1c\x1da\x1e\x1f",
                "\u00a0a\u3000",
                "\u200ba",
                "\x85a\u2028",
                "\ta\n",
            ]
        ],
    }
    (FIXTURES / "py_semantics.json").write_text(
        json.dumps(semantics, ensure_ascii=False, indent=0) + "\n", encoding="utf-8"
    )
    print(
        f"fixtures: {len(entries)} casos de validação; {sum(map(len, semantics.values()))} valores de semântica"
    )
    return 0


# ------------------------------------------------------------------------------------------ carga


def cpu_ms(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(") ", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) * 1000 / os.sysconf("SC_CLK_TCK")


def measure(server, case, count, concurrency, warmup):
    method, path, headers, body = case
    for _ in range(warmup):
        request(server.port, method, path, headers, body)
    latencies: list[float] = []
    lock = threading.Lock()
    remaining = [count]

    def worker():
        while True:
            with lock:
                if remaining[0] == 0:
                    return
                remaining[0] -= 1
            started = time.perf_counter()
            status, _, _ = request(server.port, method, path, headers, body)
            elapsed = time.perf_counter() - started
            assert status == 200, status
            with lock:
                latencies.append(elapsed)

    cpu_before = cpu_ms(server.process.pid)
    started = time.perf_counter()
    threads = [threading.Thread(target=worker) for _ in range(concurrency)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    wall = time.perf_counter() - started
    cpu_used = cpu_ms(server.process.pid) - cpu_before
    latencies.sort()

    def pct(p):
        return latencies[min(len(latencies) - 1, int(len(latencies) * p))] * 1000

    return {
        "n": count,
        "conc": concurrency,
        "min_ms": round(latencies[0] * 1000, 2),
        "p50_ms": round(statistics.median(latencies) * 1000, 2),
        "p95_ms": round(pct(0.95), 2),
        "p99_ms": round(pct(0.99), 2),
        "rps": round(count / wall, 2),
        "cpu_ms_por_req": round(cpu_used / count, 2),
        "pico_rss_mb": round(server.peak_rss_kb() / 1024, 1),
    }


def responsiveness(server, recommend_case, background, samples=200):
    """Latência de /health enquanto há `background` recomendações em andamento."""

    stop = threading.Event()

    def load():
        while not stop.is_set():
            request(server.port, *recommend_case)

    threads = [threading.Thread(target=load) for _ in range(background)]
    for thread in threads:
        thread.start()
    time.sleep(1.0)
    latencies = []
    for _ in range(samples):
        started = time.perf_counter()
        request(server.port, "GET", "/health")
        latencies.append((time.perf_counter() - started) * 1000)
        time.sleep(0.005)
    stop.set()
    for thread in threads:
        thread.join()
    latencies.sort()
    return {
        "recomendações_em_paralelo": background,
        "health_p50_ms": round(statistics.median(latencies), 2),
        "health_p99_ms": round(latencies[int(len(latencies) * 0.99)], 2),
    }


def run_bench(kinds, scale) -> int:
    catalog = str(ROOT / "data" / "catalog.json")
    reco = post({"budget_cents": 300_000, "currency": "BRL"})
    low = post({"budget_cents": 100_000, "currency": "BRL"})
    health = ("GET", "/health", {}, None)
    listing = ("GET", "/api/v1/catalog/components", {}, None)
    # (nome, caso, amostras python, amostras rust, conexões, aquecimento)
    workload = [
        ("health", health, 2000, 2000, 1, 100),
        ("health x16", health, 4000, 4000, 16, 100),
        ("catalog", listing, 500, 500, 1, 20),
        ("recommend R$3000", reco, 20, 300, 1, 2),
        ("recommend R$1000", low, 20, 300, 1, 2),
        ("recommend x4", reco, 16, 400, 4, 2),
        ("recommend x16", reco, 16, 400, 16, 2),
    ]
    print(f"carga inicial da máquina: {os.getloadavg()}; {os.cpu_count()} CPUs")
    for kind, binary in kinds:
        print(f"== {kind} ({binary or 'uvicorn'})", flush=True)
        for name, case, py_count, rs_count, concurrency, warmup in workload:
            server = Server("python" if kind == "python" else "rust", catalog, binary)
            try:
                count = py_count if kind == "python" else max(1, int(rs_count * scale))
                result = measure(server, case, count, concurrency, warmup)
                print(f"{name:<18} {result} load={os.getloadavg()[0]:.1f}", flush=True)
            finally:
                server.stop()
        server = Server("python" if kind == "python" else "rust", catalog, binary)
        try:
            print(
                f"startup {server.startup_seconds * 1000:.0f} ms; "
                f"RSS pós-startup {server.peak_rss_kb() / 1024:.1f} MB; "
                f"{responsiveness(server, reco, 8, 40 if kind == 'python' else 200)}",
                flush=True,
            )
        finally:
            server.stop()
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-fixtures", action="store_true")
    parser.add_argument("--bench", action="store_true")
    parser.add_argument("--fuzz", type=int, default=3000, help="casos de fuzz de JSON")
    parser.add_argument("--rust-only", action="store_true", help="--bench sem o Python")
    parser.add_argument(
        "--also-rust-bin",
        action="append",
        default=[],
        metavar="ROTULO=CAMINHO",
        help="--bench: mede também outro binário, por exemplo um build anterior",
    )
    parser.add_argument("--scale", type=float, default=1.0, help="--bench: fator de amostras Rust")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        if args.write_fixtures:
            return write_fixtures(Path(tmp))
        if args.bench:
            kinds = [] if args.rust_only else [("python", None)]
            kinds.append(("rust", None))
            for item in args.also_rust_bin:
                label, _, path = item.partition("=")
                kinds.append((label, Path(path)))
            return run_bench(kinds, args.scale)
        return run_comparison(Path(tmp), args.fuzz)


if __name__ == "__main__":
    sys.exit(main())
