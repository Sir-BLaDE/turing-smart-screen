# GameHUD / Turing Smart Screen - Rust whole-app port (Option 3)

## Goal
Port the real running program (`main.exe` behavior) to Rust with behavior parity for the user's TURZX 8" GameHUD setup, while keeping the original Python as reference/fallback during migration.

## Scope (default unless user changes)
- In scope: `main` monitor runtime, USB/TURZX display path, sensor collection/POWER rows, tray actions, config loading, reconnection, CLI flags (`--demo`, `--snapshot`, `--dump-sensors`), `gamehudctl` (already Rust pilot).
- Keep compatible: `config.yaml` keys, GameHUD theme files/layout, `gamehud_*.txt`, `connection_status.json`, `gamehud_diag.json`, log location/meaning, Windows install path and scheduled-task startup.
- Out of scope for first cuts: theme editor GUI rewrite, installer GUI rewrite, Linux/mac packaging parity beyond current Windows target.

## Current measured state
- Local = GitHub `main` @ 267126a.
- Installed running monitor: original Python-built `main.exe` (PID observed earlier), connected.
- Rust pilot done: `gamehudctl` replaced locally and verified.

## Units / waves (high level)
| Unit | State | Notes |
|---|---|---|
| gamehudctl CLI | done (pilot, local deploy) | Rust binary verified and installed locally (backup .bak). |
| shared diag/status/config reader | partial | gamehudctl-rs reads status/diag/config/log; app has own minimal logic. |
| demo/snapshot/dump-sensors CLI mode | partial | `--dump-sensors` and `--demo --snapshot` native in Rust (functional). Snapshot is not pixel-perfect vs Python demo. |
| config + theme model loader | partial | Minimal YAML theme loader for demo snapshot (GameHUD subset). |
| sensor runtime (AUTO/LHM/Python bridge) | open | Highest risk: pythonnet/LHM/Win32/admin. |
| LCD USB TURZX protocol | open | High risk: pyusb/libusb behavior, reconnection. |
| render/scheduler loop | open | Must preserve theme output. |
| tray + Windows integration | open | pystray/win32api/task/autostart. |
| full front door replacement (`main`) | partial (local) | Rust front door installed as `main.exe`; delegates real monitor runtime to `main_legacy.exe`. Auto-elevates only for monitor mode. |

## Decisions needed (blocking)
- D1: Compatibility bar = behavior-compatible for TURZX GameHUD (not line-by-line Python internals). Recommended: yes.
- D2: Keep Python as fallback behind Rust front door until each slice passes on real hardware. Recommended: yes.
- D3: LHM/.NET sensor boundary: call existing LHM/bridge vs reimplement. Recommended: keep boundary, do not reimplement LHM.
- D4: GUI (configure/theme-editor) stays Python initially. Recommended: yes.
- D5: First Rust `main` target = Windows only. Recommended: yes.

## Next step
Build `rust/app` front door that can run `status/snapshot/dump-sensors/demo` in Rust where safe and delegate unsupported runtime paths to original Python main, with explicit logs.
