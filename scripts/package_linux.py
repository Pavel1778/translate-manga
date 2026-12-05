#!/usr/bin/env python3
"""Упаковка собранного Tauri .deb в releases/ с исправлением зависимостей Debian 13."""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUNDLE_DIR = ROOT / "src-tauri" / "target" / "release" / "bundle" / "deb"
VERSION = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))["version"]
RELEASES = ROOT / "releases" / VERSION


def main() -> int:
    candidates = sorted(BUNDLE_DIR.glob("*.deb"), key=lambda path: path.stat().st_mtime)
    if not candidates:
        print(f"Не найден .deb в {BUNDLE_DIR}", file=sys.stderr)
        return 1
    source = candidates[-1]
    RELEASES.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="zps-deb-"))
    package = work / "pkg"
    subprocess.run(["dpkg-deb", "-R", str(source), str(package)], check=True)

    control = package / "DEBIAN" / "control"
    lines = []
    for line in control.read_text(encoding="utf-8").splitlines():
        if line.startswith("Depends:"):
            dependencies = [item.strip() for item in line.split(":", 1)[1].split(",") if item.strip()]
            # Debian 13: пакет libgtk-3-0 переименован в libgtk-3-0t64.
            dependencies = [item for item in dependencies if item != "libgtk-3-0"]
            unique: list[str] = []
            for item in dependencies:
                if item not in unique:
                    unique.append(item)
            line = "Depends: " + ", ".join(unique)
        lines.append(line)
    control.write_text("\n".join(lines) + "\n", encoding="utf-8")

    applications = package / "usr/share/applications"
    for desktop in applications.glob("*.desktop"):
        desktop.rename(applications / "zato-pereveli-studio.desktop")

    target = RELEASES / f"zato-pereveli-studio_{VERSION}_amd64.deb"
    if target.exists():
        target.unlink()
    subprocess.run(
        ["dpkg-deb", "--build", "--root-owner-group", str(package), str(target)],
        check=True,
    )
    shutil.rmtree(work, ignore_errors=True)
    print(f"Готово: {target} ({target.stat().st_size} байт)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
