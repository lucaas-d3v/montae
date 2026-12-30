import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import kabum
import ofertas
import precos

URL = "https://www.kabum.com.br/produto/10/ssd-teste"
PRICE = {
    "id": "ssd-teste-kabum", "component_id": "ssd-teste", "store": "KaBuM!", "price_cents": 10000, "pix_price_cents": 9000, "currency": "BRL",
    "url": URL, "in_stock": True, "observed_at": "2026-12-20T00:00:00Z", "origin": "manual", "sold_by": "partner", "seller": "Loja A",
    "source": "KaBuM! - página do produto (marketplace; preço regular exibido)", "note": "Preço regular registrado; valor à vista/PIX exibido: R$ 90,00; vendedor no marketplace: Loja A.",
}
SEEN = "2026-12-24T05:00:00Z"


def page(**changes):
    product = {"id": 10, "friendlyName": "ssd-teste", "available": True, "sellerName": "Loja A", "prices": {"price": 100.0, "priceWithDiscount": 90.0}, **changes}
    return f'<script id="__NEXT_DATA__" type="application/json">{json.dumps({"props": {"pageProps": {"product": product}}})}</script>'


def read(accepted=False, **changes):
    return kabum.entry(PRICE, kabum.read_product(page(**changes)), SEEN, accepted)


class Entry(unittest.TestCase):
    def test_reads_price_and_pix(self):
        self.assertEqual(read(), {"id": PRICE["id"], "visto_em": SEEN, "preco": "100,00", "pix": "90,00"})

    def test_sold_out_keeps_the_last_price(self):
        self.assertEqual(read(available=False, prices={"price": 0, "priceWithDiscount": 0}), {"id": PRICE["id"], "visto_em": SEEN, "esgotado": True})

    def test_only_a_changed_seller_enters_the_batch(self):
        self.assertEqual(read(sellerName="Loja B")["vendedor"], "Loja B")
        self.assertEqual(read(sellerName="KaBuM!")["vendedor"], "")

    def test_strange_pages_go_to_a_person(self):
        for changes in ({"id": 11}, {"friendlyName": "ssd-outro"}, {"prices": {"price": 200.0, "priceWithDiscount": 90.0}}, {"prices": {"price": 90.0, "priceWithDiscount": 100.0}}, {"prices": {}}):
            with self.subTest(changes), self.assertRaises(ValueError):
                read(**changes)
        with self.assertRaises(ValueError):
            kabum.read_product("<html>manutenção</html>")
        with self.assertRaises(ValueError):
            kabum.address(URL + "?seller_offer_id=1")

    def test_an_accepted_big_change_is_marked(self):
        self.assertIs(read(accepted=True, prices={"price": 200.0, "priceWithDiscount": 180.0})["mudou_muito"], True)


class Run(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.batch, self.catalog = Path(folder.name) / "lote.json", Path(folder.name) / "catalog.json"
        other = {**PRICE, "id": "ssd-2-kabum", "url": "https://www.kabum.com.br/produto/11/ssd-2"}
        amazon = {**PRICE, "id": "ssd-x-terabyte", "url": "https://www.terabyteshop.com.br/produto/1/x"}
        self.catalog.write_text(json.dumps({"components": [{"id": "ssd-teste", "short_name": "SSD"}], "prices": [PRICE, other, amazon], "updated_at": "2026-12-20T00:00:00Z"}))
        for patch in (mock.patch.object(ofertas, "CATALOG", self.catalog), mock.patch.object(kabum.time, "sleep")):
            patch.start()
            self.addCleanup(patch.stop)

    def run_tool(self, fetch):
        out = io.StringIO()
        with mock.patch.object(kabum, "fetch", side_effect=fetch) as fetched, contextlib.redirect_stdout(out):
            self.code = kabum.main([str(self.batch), "--todas"])
        return fetched, out.getvalue()

    def test_reads_only_kabum_and_the_batch_can_be_applied(self):
        fetched, _ = self.run_tool(lambda url: page() if url == URL else page(id=11, friendlyName="ssd-2", sellerName="Loja B"))
        self.assertEqual((fetched.call_count, self.code), (2, 0))
        with contextlib.redirect_stdout(io.StringIO()):
            precos.main(["aplicar", str(self.batch)])
        prices = {price["id"]: price for price in json.loads(self.catalog.read_text())["prices"]}
        self.assertEqual(prices["ssd-2-kabum"]["seller"], "Loja B")
        self.assertIn("vendedor no marketplace: Loja B", prices["ssd-2-kabum"]["note"])
        self.assertNotIn("Loja A", prices["ssd-2-kabum"]["note"])
        self.assertEqual(prices["ssd-x-terabyte"]["observed_at"], PRICE["observed_at"])

    def test_stops_at_the_first_refusal(self):
        fetched, out = self.run_tool(kabum.Refused("HTTP 403"))
        self.assertEqual(fetched.call_count, 1)
        self.assertEqual(json.loads(self.batch.read_text()), [])
        self.assertIn("recusou", out)
        self.assertEqual(self.code, 1)

    def test_fails_when_most_pages_cannot_be_read(self):
        self.run_tool(lambda url: "<html>nova página</html>")
        self.assertEqual(self.code, 1)

    def rise(self, *prices):
        values = iter(prices)
        return self.run_tool(lambda url: page(id=11, friendlyName="ssd-2") if url != URL else page(prices={"price": (value := next(values)), "priceWithDiscount": value}))[1]

    def test_a_big_rise_read_twice_enters_the_batch(self):
        self.rise(140.0, 140.0)
        batch = {entry["id"]: entry for entry in json.loads(self.batch.read_text())}
        self.assertEqual((batch[PRICE["id"]]["preco"], batch[PRICE["id"]]["mudou_muito"]), ("140,00", True))

    def test_a_drop_an_absurd_rise_or_a_value_that_changes_goes_to_a_person(self):
        for prices in ((60.0,), (1000.0,), (140.0, 150.0)):
            with self.subTest(prices):
                self.assertIn("Para uma pessoa olhar", self.rise(*prices))
                self.assertNotIn(PRICE["id"], [entry["id"] for entry in json.loads(self.batch.read_text())])

    def ready(self, fetch):
        path = self.batch.parent / "pc-pronto.json"
        build = {"name": "PC A", "url": URL, "pix_cents": 8000, "card_cents": 9000, "gpu": None}
        path.write_text(json.dumps({"observed_at": "antes", "store": "KaBuM!", "builds": [build, {**build, "name": "PC B", "url": URL.replace("10/ssd-teste", "11/ssd-2")}]}))
        with mock.patch.object(kabum, "fetch", side_effect=fetch), contextlib.redirect_stdout(io.StringIO()):
            problems = kabum.update_ready(path)
        return problems, json.loads(path.read_text())

    def test_ready_made_prices_are_renewed_and_sold_out_leaves(self):
        problems, data = self.ready(lambda url: page() if url == URL else page(id=11, friendlyName="ssd-2", available=False))
        self.assertEqual(problems, [])
        self.assertEqual([(b["name"], b["pix_cents"], b["card_cents"]) for b in data["builds"]], [("PC A", 9000, 10000)])
        self.assertNotEqual(data["observed_at"], "antes")

    def test_ready_made_stays_as_it_was_if_one_page_fails(self):
        problems, data = self.ready(lambda url: page())
        self.assertEqual(len(problems), 1)
        self.assertEqual(data["observed_at"], "antes")
        self.assertEqual(data["builds"][0]["pix_cents"], 8000)


if __name__ == "__main__":
    unittest.main()
