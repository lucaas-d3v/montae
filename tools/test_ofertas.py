"""Testes de tools/ofertas.py com respostas gravadas à mão; nenhuma loja é consultada."""

import contextlib
import hashlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ofertas  # noqa: E402

XEON = "cpu-intel-xeon-e5-2650-v4"
ENV = {name: "x" for names in ofertas.CREDENTIALS.values() for name in names}


def fake_fetch(url, data=None, headers=None):
    if "aliexpress" in url:
        products = [
            {"product_title": "Xeon E5 2650 V4 SR2N3", "target_sale_price": "49.90",
             "product_detail_url": "https://pt.aliexpress.com/item/1.html", "promotion_link": "https://s.click.aliexpress.com/e/_a"},
            {"product_title": "Kit placa X99 + Xeon E5 2650 V4", "target_sale_price": "10.00",
             "product_detail_url": "https://pt.aliexpress.com/item/2.html"},
        ]
        return {"aliexpress_affiliate_product_query_response": {"resp_result": {"result": {"products": {"product": products}}}}}
    if "shopee" in url:
        return {"data": {"productOfferV2": {"nodes": [
            {"productName": "XEON E5-2650V4 Processador", "priceMin": "52.81",
             "productLink": "https://shopee.com.br/product/1/2", "offerLink": "https://s.shopee.com.br/abc"}]}}}
    if "oauth/token" in url:
        assert b"grant_type=client_credentials" in data
        return {"access_token": "token-de-teste"}
    if "mercadolibre" in url:
        assert headers["authorization"] == "Bearer token-de-teste"
    if "products/search" in url:
        return {"results": [{"id": "MLB1", "name": "Intel Xeon E5-2650 v4"}]}
    return {"results": [{"price": 210, "currency_id": "BRL"}, {"price": 199.9, "currency_id": "BRL"}]}


class Ofertas(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        self.catalog = self.dir / "catalog.json"
        shutil.copy(ofertas.CATALOG, self.catalog)
        for patch in (mock.patch.object(ofertas, "CATALOG", self.catalog), mock.patch.object(ofertas, "fetch", fake_fetch),
                      mock.patch.dict(os.environ, ENV)):
            patch.start()
            self.addCleanup(patch.stop)

    def run_cli(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ofertas.main([str(a) for a in args])
        return out.getvalue()

    def price(self, price_id):
        return next(p for p in json.loads(self.catalog.read_text())["prices"] if p["id"] == price_id)

    def test_import_tax_brackets(self):
        self.assertEqual(ofertas.import_total(5281, 5.40), 6601)  # até US$ 50: só ICMS
        self.assertEqual(ofertas.import_total(27000, 5.40), 33750)  # exatamente US$ 50
        self.assertEqual(ofertas.import_total(54000, 5.40), 87750)  # US$ 100: 60% menos US$ 30, mais ICMS

    def test_prices(self):
        for text in ("1.294,11", "1294.11", "R$ 1.294,11", 1294.11):
            self.assertEqual(ofertas.to_cents(text), 129411)
        with self.assertRaises(ValueError):
            ofertas.to_cents("0")

    def test_signatures(self):
        self.assertEqual(ofertas.aliexpress_sign({"b": "2", "a": "1"}, "s"), ofertas.aliexpress_sign({"a": "1", "b": "2"}, "s"))
        expected = hashlib.sha256(b'id10{"q":1}secret').hexdigest()
        self.assertIn(f"Signature={expected}", ofertas.shopee_headers("id", "secret", '{"q":1}', 10)["authorization"])

    def test_search_then_approve(self):
        found = self.dir / "c.json"
        output = self.run_cli("buscar", "--peca", XEON, "--pausa", 0, "--arquivo", found)
        self.assertEqual([o["store"] for o in json.loads(found.read_text())], ["AliExpress", "Shopee", "Mercado Livre"])
        self.assertNotIn("Kit placa", output)
        self.run_cli("aprovar", 2, 3, "--importado", 2, "--dolar", 5.4, "--arquivo", found)
        shopee = self.price(f"{XEON}-shopee")
        self.assertEqual((shopee["price_cents"], shopee["import_tax_cents"], shopee["origin"]), (6601, 1320, "api"))
        self.assertEqual(shopee["affiliate_url"], "https://s.shopee.com.br/abc")
        national = self.price(f"{XEON}-mercado-livre")
        self.assertEqual(national["price_cents"], 19990)
        self.assertNotIn("import_tax_cents", national)

    def test_add_replaces_and_rejects_bad_input(self):
        base = ["adicionar", "--peca", XEON, "--loja", "Shopee", "--link", "https://shopee.com.br/x-i.1.2"]
        self.run_cli(*base, "--preco", "60,00")
        self.run_cli(*base, "--preco", "52,81", "--importado", "--dolar", 5.4)
        self.assertEqual(self.price(f"{XEON}-shopee")["price_cents"], 6601)
        for bad in (["--preco", "1", "--importado"], ["--preco", "1", "--link", "https://shopee.com.br.evil.com/x"], ["--preco", "1", "--peca", "nao-existe"]):
            with self.assertRaises(SystemExit):
                self.run_cli(*base, *bad)

    def test_search_only_cheaper_than_the_catalog(self):
        self.run_cli("buscar", "--peca", XEON, "--pausa", 0, "--arquivo", self.dir / "todas.json")
        everything = ofertas.load(self.dir / "todas.json")
        cheapest = min(offer["price_cents"] for offer in everything)
        catalog = ofertas.load(self.catalog)
        for price in catalog["prices"]:
            if price["component_id"] == XEON:
                price["price_cents"] = cheapest + 1
        self.catalog.write_text(json.dumps(catalog))
        out = self.run_cli("buscar", "--peca", XEON, "--pausa", 0, "--mais-baratas", "--arquivo", self.dir / "baratas.json")
        self.assertEqual({offer["price_cents"] for offer in ofertas.load(self.dir / "baratas.json")}, {cheapest})
        self.assertIn(f"hoje: {ofertas.brl(cheapest + 1)}", out)

    def test_searches_match_the_catalog_name_and_refuse_neighbours(self):
        searches = {s["component_id"]: s for s in ofertas.load(ofertas.SEARCHES)["searches"]}
        for component, right, wrong in [
            ("cpu-amd-ryzen-3-3200g", "Processador AMD Ryzen 3 3200G AM4", "Processador AMD Ryzen 3 3200GE"),
            ("gpu-msi-rtx5060-ventus-2x-oc", "Placa MSI RTX 5060 Ventus 2X OC", "Placa MSI RTX 5060 Ti Ventus 2X OC"),
            ("ram-sgmax-sgm8gl2666l21d", "Memória SGMAX 8GB DDR4 2666", "Memória SGMAX 128GB DDR4 2666"),
            ("mb-gigabyte-a520m-k-v2", "Placa mãe Gigabyte A520M K V2", "Placa mãe Gigabyte A520M DS3H V2"),
        ]:
            self.assertTrue(ofertas.matches(right, searches[component]), component)
            self.assertFalse(ofertas.matches(wrong, searches[component]), component)

    def test_every_search_points_to_a_catalog_part(self):
        ids = {c["id"] for c in json.loads(self.catalog.read_text())["components"]}
        for search in ofertas.load(ofertas.SEARCHES)["searches"]:
            self.assertIn(search["component_id"], ids)


if __name__ == "__main__":
    unittest.main()
