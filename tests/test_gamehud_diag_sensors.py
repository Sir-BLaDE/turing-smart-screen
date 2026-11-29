"""El diagnóstico publicado conserva las 5 filas POWER y su sensor de origen."""

import os
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
os.environ["GAMEHUD_SIMU"] = "1"
os.environ["GAMEHUD_DEMO"] = "1"

from library.sensors import sensors_gamehud as gh  # noqa: E402


class DiagnosticsTest(unittest.TestCase):
    def test_five_rows_with_source(self):
        gh._VOLT["t"] = -1e9
        data = gh.diagnostics()
        rows = data["power"]
        self.assertEqual([row["label"] for row in rows],
                         ["+12V", "+5V", "VSoC", "CPU PWR", "GPU PWR"])
        self.assertTrue(all(row["status"] == "OK" for row in rows), rows)
        self.assertTrue(all(row["source"] and row["source"] != "-" for row in rows), rows)
        self.assertEqual(data["provider"], "DEMO")


if __name__ == "__main__":
    unittest.main()
