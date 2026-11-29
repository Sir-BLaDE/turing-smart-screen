"""Tests del CLI de diagnóstico: lee archivos de estado, sin hardware ni administrador."""

import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CTL = ROOT / "gamehudctl.py"


class GamehudCtlTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.base = Path(self.tmp.name)
        self.env = os.environ.copy()
        self.env["GAMEHUD_HOME"] = str(self.base)

    def tearDown(self):
        self.tmp.cleanup()

    def run_ctl(self, *args):
        return subprocess.run(
            [sys.executable, str(CTL)] + list(args),
            env=self.env, capture_output=True, text=True, timeout=30,
        )

    def write_state(self, connected=True):
        (self.base / "connection_status.json").write_text(json.dumps({
            "connected": connected, "reconnecting": False,
            "message": "Conectado" if connected else "Desconectado",
            "last_change": time.time(),
        }), encoding="utf-8")
        (self.base / "gamehud_diag.json").write_text(json.dumps({
            "ts": time.time(), "provider": "LHMDLL",
            "power": [
                {"label": label, "value": 12.0, "unit": "V", "status": "OK",
                 "source": "LHM/" + label, "age_s": 0.2}
                for label in ("+12V", "+5V", "VSoC", "CPU PWR", "GPU PWR")
            ],
            "errors": [],
        }), encoding="utf-8")

    def test_status_json(self):
        self.write_state()
        proc = self.run_ctl("status", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        data = json.loads(proc.stdout)
        self.assertTrue(data["connected"])
        self.assertLess(data["age_s"], 10)

    def test_sensors_json_keeps_five_rows(self):
        self.write_state()
        proc = self.run_ctl("sensors", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        data = json.loads(proc.stdout)
        self.assertEqual([row["label"] for row in data["power"]],
                         ["+12V", "+5V", "VSoC", "CPU PWR", "GPU PWR"])
        self.assertTrue(all(row["status"] == "OK" for row in data["power"]))

    def test_sensors_text(self):
        self.write_state()
        proc = self.run_ctl("sensors")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("+12V", proc.stdout)
        self.assertIn("GPU PWR", proc.stdout)
        self.assertIn("LHM/", proc.stdout)

    def test_doctor_json(self):
        self.write_state()
        proc = self.run_ctl("doctor", "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        data = json.loads(proc.stdout)
        names = {check["name"] for check in data["checks"]}
        self.assertIn("power", names)
        self.assertIn("conexion", names)
        by_name = {check["name"]: check["ok"] for check in data["checks"]}
        self.assertTrue(by_name["power"])
        self.assertTrue(by_name["conexion"])

    def test_sin_estado_no_explota(self):
        proc = self.run_ctl("sensors", "--json")
        self.assertEqual(proc.returncode, 1, proc.stderr)
        data = json.loads(proc.stdout)
        self.assertEqual(data["power"], [])


if __name__ == "__main__":
    unittest.main()
