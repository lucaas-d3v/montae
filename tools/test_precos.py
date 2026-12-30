"""Testes de tools/precos.py; nenhuma loja é consultada."""

import contextlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ofertas  # noqa: E402
import precos  # noqa: E402

RX = "gpu-pcyes-rx7600-8gb-edge"


class Precos(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        self.catalog = self.dir / "catalog.json"
        # Uma oferta só da peça: qual delas é perguntada primeiro depende dos guias, e não é o que se testa aqui.
        catalog = ofertas.load(ofertas.CATALOG)
        first = next(p for p in catalog["prices"] if p["component_id"] == RX)
        # Preço, estoque e vendedor fixos: o robô de preços muda os do catálogo, e em 28/12/2026 a peça esgotada travou o CI.
        first.update(price_cents=349875, pix_price_cents=297394, in_stock=True, observed_at="2026-12-20T12:00:00Z", origin="manual",
                     sold_by="partner", seller="Net Alfa Computadores",
                     note="Preço regular registrado; valor à vista/PIX exibido: R$ 2.973,94; vendedor no marketplace: Net Alfa Computadores.")
        catalog["prices"] = [p for p in catalog["prices"] if p is first or p["component_id"] != RX]
        self.catalog.write_text(json.dumps(catalog))
        for patch in (mock.patch.object(ofertas, "CATALOG", self.catalog),
                      mock.patch.object(precos, "now_iso", return_value="2027-01-10T12:00:00Z")):
            patch.start()
            self.addCleanup(patch.stop)

    def check(self, *answers, args=("--peca", RX)):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), mock.patch("builtins.input", side_effect=[*answers, EOFError]):
            precos.main(["conferir", *args])
        return out.getvalue()

    def price(self):
        return next(p for p in ofertas.load(self.catalog)["prices"] if p["component_id"] == RX)

    def test_same_price_only_moves_the_date(self):
        before = self.price()
        self.check("", "")
        self.assertEqual(self.price(), {**before, "observed_at": "2027-01-10T12:00:00Z"})
        self.assertEqual(ofertas.load(self.catalog)["updated_at"], "2027-01-10T12:00:00Z")

    def test_new_price_rewrites_the_note_and_keeps_the_seller(self):
        self.check("10x320,00", "2.720,00")
        price = self.price()
        self.assertEqual((price["price_cents"], price["pix_price_cents"]), (320000, 272000))
        self.assertEqual(price["note"], "Preço regular registrado; valor à vista/PIX exibido: R$ 2.720,00; "
                                        "vendedor no marketplace: Net Alfa Computadores.")

    def test_store_without_pix(self):
        self.check("3.400,00", "0")
        self.assertNotIn("pix_price_cents", self.price())
        self.assertNotIn("PIX", self.price()["note"])

    def test_sold_out_keeps_the_last_price(self):
        before = self.price()
        self.check("e")
        self.assertEqual((self.price()["in_stock"], self.price()["price_cents"]), (False, before["price_cents"]))

    def test_mistakes_are_asked_again(self):
        # Texto sem sentido, PIX maior que o normal e vírgula fora do lugar.
        out = self.check("abc", "3.000,00", "3.100,00", "34,98", "29,73", "n", "3.300,00", "2.900,00")
        self.assertIn("Não entendi", out)
        self.assertIn("ficou maior", out)
        self.assertEqual(self.price()["price_cents"], 330000)

    def test_skip_and_quit_change_nothing(self):
        before = self.catalog.read_text()
        self.check("p")
        self.check("s")
        self.assertEqual(self.catalog.read_text(), before)

    def test_an_amazon_price_is_never_typed(self):
        catalog = ofertas.load(self.catalog)
        price = next(p for p in catalog["prices"] if p["component_id"] == RX)
        price.update(store="Amazon Brasil", origin="api")
        catalog["prices"] = [price]
        self.catalog.write_text(json.dumps(catalog))
        before = self.catalog.read_text()
        self.assertIn("API oficial", self.check("1,00", "1,00", "s"))
        self.assertEqual(self.catalog.read_text(), before)

    def apply(self, *entries):
        lote = self.catalog.parent / "lote.json"
        lote.write_text(json.dumps(entries))
        with contextlib.redirect_stdout(io.StringIO()):
            precos.main(["aplicar", str(lote)])

    def test_a_batch_keeps_the_date_each_page_was_seen(self):
        price = self.price()
        seen = (precos.expires(price) - precos.MAX_AGE + precos.dt.timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
        self.apply({"id": price["id"], "visto_em": seen, "preco": "10x330,00", "pix": "2.900,00"})
        self.assertEqual((self.price()["observed_at"], self.price()["price_cents"], self.price()["pix_price_cents"]), (seen, 330000, 290000))

    def test_a_batch_with_any_mistake_writes_nothing(self):
        price = self.price()
        before = self.catalog.read_text()
        newer = (precos.expires(price) - precos.MAX_AGE + precos.dt.timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
        good = {"id": price["id"], "visto_em": newer}
        for bad in (
            {"id": "nao-existe", "visto_em": newer},
            {"id": price["id"], "visto_em": "2026-01-01T00:00:00Z"},
            {"id": price["id"], "visto_em": "2999-01-01T00:00:00Z"},
            {"id": price["id"], "visto_em": newer, "preco": "10,00", "pix": "9,00"},
            {"id": price["id"], "visto_em": newer, "pix": "9.999,00"},
            {"id": price["id"], "visto_em": newer, "valor": "10,00"},
        ):
            with self.subTest(bad=bad), self.assertRaises(SystemExit):
                self.apply(good, bad)
            self.assertEqual(self.catalog.read_text(), before)

    def test_recommended_builds_come_first(self):
        rows = precos.queue(ofertas.load(self.catalog), True)
        used = [row[2] for row in rows]
        self.assertEqual(used, sorted(used, reverse=True))
        self.assertTrue(used[0])
        dates = [row[0]["observed_at"] for row in rows if row[2]]
        self.assertEqual(dates, sorted(dates))

    def test_age_limit_matches_the_backend(self):
        source = (ofertas.ROOT / "backend/crates/core/src/catalog/mod.rs").read_text(encoding="utf-8")
        self.assertIn(f"DEFAULT_MAX_PRICE_AGE_DAYS: u32 = {precos.MAX_AGE.days};", source)


if __name__ == "__main__":
    unittest.main()
