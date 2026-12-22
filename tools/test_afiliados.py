"""Testes de tools/afiliados.py. O carregador do backend valida o catálogo gerado em `make test`."""

import contextlib
import io
import shutil
import sys
import tempfile
import unittest
import urllib.parse
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import afiliados  # noqa: E402
import ofertas  # noqa: E402


class Afiliados(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        self.catalog = self.dir / "catalog.json"
        catalog = ofertas.load(ofertas.CATALOG)
        catalog["prices"] = [afiliados.with_affiliate(price, None) for price in catalog["prices"]]
        # O catálogo só terá oferta da Amazon quando houver acesso à API oficial.
        catalog["prices"].append({"id": "exemplo-amazon-brasil", "component_id": catalog["prices"][0]["component_id"],
                                  "store": "Amazon Brasil", "price_cents": 100, "origin": "api",
                                  "url": "https://www.amazon.com.br/dp/B000000000"})
        patch = mock.patch.object(ofertas, "CATALOG", self.catalog)
        patch.start()
        self.addCleanup(patch.stop)
        afiliados.save(catalog)

    def run_cli(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            afiliados.main(list(args))
        return out.getvalue()

    def prices(self, store):
        return [price for price in ofertas.load(self.catalog)["prices"] if price["store"] == store]

    def test_kabum_points_to_the_same_listing(self):
        self.run_cli("preencher", "--loja", "kabum")
        for price in self.prices("KaBuM!"):
            link = urllib.parse.urlsplit(price["affiliate_url"])
            self.assertEqual((link.netloc, link.path), ("www.awin1.com", "/cread.php"))
            self.assertEqual(dict(urllib.parse.parse_qsl(link.query)), {"awinmid": "17729", "awinaffid": "3196224", "ued": price["url"]})
        self.assertFalse(any("affiliate_url" in price for price in self.prices("Amazon Brasil")))

    def test_amazon_keeps_the_page_and_replaces_an_old_tag(self):
        self.assertEqual(afiliados.amazon_link("https://www.amazon.com.br/dp/B0?th=1&tag=outro-20", "montae-20"),
                         "https://www.amazon.com.br/dp/B0?th=1&tag=montae-20")
        self.run_cli("preencher", "--loja", "amazon", "--tag", "montae-20")
        self.assertEqual([price["affiliate_url"] for price in self.prices("Amazon Brasil")],
                         ["https://www.amazon.com.br/dp/B000000000?tag=montae-20"])

    def test_amazon_needs_a_valid_tag(self):
        for args in ([], ["--tag", "montae"], ["--tag", "x&y-20"]):
            with self.assertRaises(SystemExit):
                self.run_cli("preencher", "--loja", "amazon", *args)

    def test_filling_twice_changes_nothing_and_remove_restores(self):
        before = self.catalog.read_text()
        self.run_cli("preencher", "--loja", "kabum")
        self.assertTrue(self.run_cli("preencher", "--loja", "kabum").startswith("0 links"))
        self.run_cli("remover", "--loja", "kabum")
        self.assertEqual(self.catalog.read_text(), before)

    def test_ids_match_the_backend_loader(self):
        files = (ofertas.ROOT / "backend/crates/core/src").rglob("*.rs")
        source = "".join(path.read_text(encoding="utf-8") for path in files)
        for number in (afiliados.AWIN_MERCHANT, afiliados.AWIN_PUBLISHER):
            # Sem assertIn: a falha despejaria o código inteiro no log.
            self.assertTrue(number in source, number)


if __name__ == "__main__":
    unittest.main()
