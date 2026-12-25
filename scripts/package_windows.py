#!/usr/bin/env python3
"""Копирование собранного NSIS-установщика Tauri в releases/."""
from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUNDLE = ROOT / "src-tauri" / "target" / "x86_64-pc-windows-msvc" / "release" / "bundle" / "nsis"
VERSION = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))["version"]
RELEASES = ROOT / "releases" / VERSION


def main() -> int:
    installers = sorted(BUNDLE.glob("*.exe"), key=lambda path: path.stat().st_mtime)
    if not installers:
        print(f"Не найден .exe установщик в {BUNDLE}", file=sys.stderr)
        return 1
    source = installers[-1]
    RELEASES.mkdir(parents=True, exist_ok=True)
    target = RELEASES / f"zato-pereveli-studio_{VERSION}_x64-setup.exe"
    shutil.copy2(source, target)
    print(f"Готово: {target} ({target.stat().st_size} байт)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
