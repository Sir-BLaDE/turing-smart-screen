"""Publicación atómica del diagnóstico de GameHUD para ``gamehudctl``.

``main.exe`` escribe cada segundo; el CLI lee sin bloquear y sin permisos.
"""

import json
import os
import time
from pathlib import Path

_LAST = {"ts": 0.0, "path": None}


def default_path():
    install = Path.home() / "AppData" / "Local" / "Programs" / "Turing System Monitor"
    explicit = os.environ.get("GAMEHUD_HOME")
    if explicit:
        base = Path(explicit)
    elif (Path.cwd() / "connection_status.json").is_file():
        base = Path.cwd()          # ejecutando desde la fuente
    else:
        base = install
    return base / "gamehud_diag.json"


def publish(payload, path=None, min_interval=1.0):
    """Escribe ``payload`` como JSON, como muy pronto cada ``min_interval`` segundos.

    Devuelve ``True`` si se escribió. El fichero se reemplaza por completo para
    que el lector nunca vea un JSON a medias.
    """
    target = Path(path) if path else default_path()
    now = time.monotonic()
    if (_LAST["path"] == str(target) and now - _LAST["ts"] < min_interval):
        return False
    data = dict(payload)
    data.setdefault("ts", time.time())
    try:
        target.parent.mkdir(parents=True, exist_ok=True)
        tmp = target.with_suffix(target.suffix + ".tmp")
        with open(tmp, "w", encoding="utf-8") as handle:
            json.dump(data, handle, ensure_ascii=False, default=str)
        os.replace(tmp, target)
        _LAST.update(ts=now, path=str(target))
        return True
    except OSError:
        return False


def read(path=None):
    target = Path(path) if path else default_path()
    try:
        with open(target, encoding="utf-8-sig", errors="replace") as handle:
            data = json.load(handle)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}
