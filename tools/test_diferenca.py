import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import diferenca


def guides(**totals):
    return {"budgets": [{"budgetCents": int(key[1:]), "build": total and {"totalCents": total, "parts": [{"name": "SSD"}]}} for key, total in totals.items()]}


class Diferenca(unittest.TestCase):
    def compare(self, before, after):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            files = [Path(folder) / name for name in ("antes.json", "depois.json")]
            for path, data in zip(files, (before, after)):
                path.write_text(json.dumps(data))
            return diferenca.main(files), out.getvalue()

    def test_a_small_change_is_safe(self):
        code, text = self.compare(guides(b200000=190000), guides(b200000=195000))
        self.assertEqual(code, 0)
        self.assertIn("R$ 1.900,00 -> R$ 1.950,00", text)

    def test_only_a_budget_without_pc_stops(self):
        self.assertEqual(self.compare(guides(b200000=190000), guides(b200000=None))[0], 1)
        code, text = self.compare(guides(b200000=100000), guides(b200000=130000))
        self.assertEqual(code, 0)
        self.assertIn("mudou muito", text)
        self.assertEqual(self.compare(guides(b200000=None), guides(b200000=None))[0], 0)


if __name__ == "__main__":
    unittest.main()
