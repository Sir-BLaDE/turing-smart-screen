#!/usr/bin/env python3
"""gamehudctl - diagnóstico de Turing System Monitor (GameHUD).

No requiere administrador: lee los archivos de estado que publica ``main.exe``.
Uso:
    gamehudctl.py status [--json]
    gamehudctl.py sensors [--json]
    gamehudctl.py doctor [--json]
"""

import argparse
import json
import os
import platform
import sys
import time
from pathlib import Path

INSTALL_DIR = Path(os.environ.get(
    "GAMEHUD_HOME",
    str(Path.home() / "AppData" / "Local" / "Programs" / "Turing System Monitor"),
))


def _base_dir():
    """GAMEHUD_HOME manda; si no, el directorio del exe y, por último, el de instalación."""
    here = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parent))
    explicit = os.environ.get("GAMEHUD_HOME")
    candidates = ([Path(explicit)] if explicit else []) + [here, Path(__file__).resolve().parent, INSTALL_DIR]
    for cand in candidates:
        if (cand / "connection_status.json").is_file():
            return cand
    return candidates[0]


BASE = _base_dir()
STATUS_FILE = BASE / "connection_status.json"
DIAG_FILE = BASE / "gamehud_diag.json"
LOG_FILE = BASE / "log.log"
CONFIG_FILE = BASE / "config.yaml"

POWER_LABELS = ("+12V", "+5V", "VSoC", "CPU PWR", "GPU PWR")


def _read_json(path):
    try:
        with open(path, encoding="utf-8-sig", errors="replace") as handle:
            data = json.load(handle)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def _age(ts):
    try:
        return max(0.0, time.time() - float(ts))
    except (TypeError, ValueError):
        return None


def _status():
    data = _read_json(STATUS_FILE)
    return {
        "connected": bool(data.get("connected", False)),
        "reconnecting": bool(data.get("reconnecting", False)),
        "message": str(data.get("message", "Sin estado")),
        "last_change": data.get("last_change"),
        "age_s": _age(data.get("last_change")),
    }


def _diag():
    data = _read_json(DIAG_FILE)
    rows = data.get("power") if isinstance(data.get("power"), list) else []
    clean = []
    for row in rows:
        if not isinstance(row, dict):
            continue
        clean.append({
            "label": str(row.get("label", "?")),
            "value": row.get("value"),
            "unit": str(row.get("unit", "")),
            "status": str(row.get("status", "SIN DATOS")),
            "source": str(row.get("source", "")),
            "age_s": row.get("age_s"),
        })
    return {
        "ts": data.get("ts"),
        "age_s": _age(data.get("ts")),
        "provider": str(data.get("provider", "desconocido")),
        "power": clean,
        "errors": data.get("errors") if isinstance(data.get("errors"), list) else [],
    }


def _config():
    """Parse mínimo de config.yaml sin dependencias (solo claves escalares)."""
    out = {}
    try:
        with open(CONFIG_FILE, encoding="utf-8-sig", errors="replace") as handle:
            for line in handle:
                line = line.strip()
                if not line or line.startswith("#") or ":" not in line:
                    continue
                key, _, value = line.partition(":")
                out[key.strip().lower()] = value.strip().strip("\"'")
    except OSError:
        pass
    return out


def _is_admin():
    if os.name != "nt":
        return False
    try:
        import ctypes
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except Exception:  # noqa
        return False


def _log_tail(n=12):
    try:
        with open(LOG_FILE, encoding="utf-8", errors="replace") as handle:
            lines = handle.readlines()
        return [line.rstrip("\r\n") for line in lines[-n:]]
    except OSError:
        return []


def _checks(status, diag, cfg):
    size = None
    try:
        size = LOG_FILE.stat().st_size
    except OSError:
        pass
    return [
        {"name": "estado", "ok": bool(status["message"]), "detail": status["message"]},
        {"name": "conexion", "ok": status["connected"], "detail": status["message"]},
        {"name": "diagnostico", "ok": diag["age_s"] is not None and diag["age_s"] < 30,
         "detail": "hace {:.0f}s".format(diag["age_s"]) if diag["age_s"] is not None else "sin datos"},
        {"name": "power", "ok": len(diag["power"]) >= 5,
         "detail": "{} de 5 filas".format(len(diag["power"]))},
        {"name": "administrador", "ok": _is_admin(),
         "detail": "sí" if _is_admin() else "no (el CLI no lo necesita)"},
        {"name": "log", "ok": size is not None and size < 512 * 1024,
         "detail": "{:.0f} KB".format(size / 1024) if size is not None else "sin log"},
    ]


def cmd_status(args):
    data = _status()
    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2))
        return 0
    print("Conexion : {}".format(data["message"]))
    print("Conectado: {}".format("si" if data["connected"] else "no"))
    print("Reconexion: {}".format("si" if data["reconnecting"] else "no"))
    if data["age_s"] is not None:
        print("Ultimo cambio: hace {:.0f}s".format(data["age_s"]))
    return 0 if data["connected"] else 1


def cmd_sensors(args):
    data = _diag()
    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2))
        return 0 if data["power"] else 1
    if not data["power"]:
        print("Sin diagnostico de sensores. El monitor debe estar ejecutandose.")
        return 1
    if data["age_s"] is not None:
        print("Proveedor: {} (hace {:.0f}s)".format(data["provider"], data["age_s"]))
    print("{:<9} {:>10} {:>4} {:<10} {:<22}".format("FILA", "VALOR", "UD", "ESTADO", "SENSOR"))
    for row in data["power"]:
        value = row["value"]
        text = "{:.3f}".format(value) if isinstance(value, (int, float)) else "-"
        print("{:<9} {:>10} {:>4} {:<10} {:<22}".format(
            row["label"][:9], text, row["unit"][:4], row["status"][:10], row["source"][:22]))
    return 0


def cmd_doctor(args):
    status, diag, cfg = _status(), _diag(), _config()
    checks = _checks(status, diag, cfg)
    diagnostics = {
        "python": platform.python_version(),
        "platform": platform.platform(),
        "base_dir": str(BASE),
        "config": {key: cfg.get(key) for key in ("revision", "com_port", "theme", "hw_sensors")},
        "status": status,
        "diag": diag,
        "checks": checks,
        "log_tail": _log_tail(),
    }
    if args.json:
        print(json.dumps(diagnostics, ensure_ascii=False, indent=2))
        return 0
    print("gamehud doctor - {}".format(diagnostics["platform"]))
    print("Directorio: {}".format(BASE))
    cfgtext = ", ".join("{}={}".format(k, v) for k, v in diagnostics["config"].items() if v)
    print("Config: {}".format(cfgtext or "sin config.yaml"))
    print("Comprobaciones:")
    for check in checks:
        print("  [{}] {:<14} {}".format("OK" if check["ok"] else "!!", check["name"], check["detail"]))
    print("Sensores:")
    for row in diag["power"]:
        print("  {:<9} {:<10} {}".format(row["label"][:9], row["status"][:10], row["source"][:40]))
    if diag["errors"]:
        print("Errores:")
        for err in diag["errors"][:5]:
            print("  {}".format(str(err)[:160]))
    print("Ultimas lineas del log:")
    for line in _log_tail():
        print("  {}".format(line[:160]))
    return 0 if all(check["ok"] for check in checks if check["name"] != "administrador") else 1


def main(argv=None):
    parser = argparse.ArgumentParser(description="Diagnostico de GameHUD sin administrador")
    subs = parser.add_subparsers(dest="command", required=True)
    for name, func, helptext in (
        ("status", cmd_status, "estado de la conexion USB"),
        ("sensors", cmd_sensors, "sensores usados por el panel POWER"),
        ("doctor", cmd_doctor, "diagnostico completo"),
    ):
        sub = subs.add_parser(name, help=helptext)
        sub.add_argument("--json", action="store_true", help="salida JSON")
        sub.set_defaults(func=func)
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
