import unittest

import conferir_api


class ConferirApi(unittest.TestCase):
    def test_finds_old_missing_and_ignores_kits(self):
        def price(name, **given):
            return {"id": name, "component_id": "a", "price_cents": 100, "in_stock": True, "sold_by": "store", **given}

        kit = price("kit", component_id="kit-1")
        answer = {"components": [{"id": "a", "prices": [price("igual"), price("antigo", price_cents=90)]}]}
        self.assertEqual(conferir_api.different({"prices": [price("igual"), price("antigo"), price("falta"), kit]}, answer), ["antigo", "falta"])
        self.assertEqual(conferir_api.different({"prices": [price("igual"), kit]}, answer), [])


if __name__ == "__main__":
    unittest.main()
