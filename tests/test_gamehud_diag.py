"""Tests de la publicación atómica del diagnóstico."""

import tempfile
import unittest
from pathlib import Path

from library import gamehud_diag


class GamehudDiagTest(unittest.TestCase):
    def test_publish_and_read(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "diag.json"
            self.assertTrue(gamehud_diag.publish({"provider": "LHMDLL"}, path))
            data = gamehud_diag.read(path)
            self.assertEqual(data["provider"], "LHMDLL")
            self.assertIn("ts", data)
            self.assertFalse((path.parent / (path.name + ".tmp")).exists())

    def test_throttle(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "diag.json"
            gamehud_diag._LAST.update(ts=0.0, path=None)
            self.assertTrue(gamehud_diag.publish({"n": 1}, path, min_interval=60))
            self.assertFalse(gamehud_diag.publish({"n": 2}, path, min_interval=60))
            self.assertEqual(gamehud_diag.read(path)["n"], 1)


if __name__ == "__main__":
    unittest.main()
