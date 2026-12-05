#!/usr/bin/env python3
"""Копирование собранного AppImage в releases/."""
from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUNDLE = ROOT / "src-tauri" / "target" / "release" / "bundle" / "appimage"
VERSION = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))["version"]
RELEASES = ROOT / "releases" / VERSION


def main() -> int:
    images = sorted(BUNDLE.glob("*.AppImage"), key=lambda path: path.stat().st_mtime)
    if not images:
        print(f"Не найден AppImage в {BUNDLE}", file=sys.stderr)
        return 1
    source = images[-1]
    RELEASES.mkdir(parents=True, exist_ok=True)
    target = RELEASES / f"zato-pereveli-studio_{VERSION}_amd64.AppImage"
    shutil.copy2(source, target)
    signature = source.with_name(source.name + ".sig")
    if signature.is_file():
        shutil.copy2(signature, target.with_name(target.name + ".sig"))
    print(f"Готово: {target} ({target.stat().st_size} байт)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
