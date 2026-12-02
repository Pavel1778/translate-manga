#!/usr/bin/env python3
"""Synchronize the application version in package.json, Cargo.toml and tauri.conf.json."""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("version")
    args = parser.parse_args()
    version = args.version.lstrip("v")
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?", version):
        print(f"FAIL: некорректная версия {args.version}", file=sys.stderr)
        return 1

    package_path = ROOT / "package.json"
    package = json.loads(package_path.read_text(encoding="utf-8"))
    package["version"] = version
    package_path.write_text(
        json.dumps(package, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    tauri_path = ROOT / "src-tauri" / "tauri.conf.json"
    tauri = json.loads(tauri_path.read_text(encoding="utf-8"))
    tauri["version"] = version
    tauri_path.write_text(
        json.dumps(tauri, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    cargo_path = ROOT / "src-tauri" / "Cargo.toml"
    cargo = cargo_path.read_text(encoding="utf-8")
    cargo, count = re.subn(
        r'(^version\s*=\s*")[^"]+(")', rf"\g<1>{version}\g<2>", cargo, count=1, flags=re.MULTILINE
    )
    if count != 1:
        print("FAIL: не удалось обновить версию в Cargo.toml", file=sys.stderr)
        return 1
    cargo_path.write_text(cargo, encoding="utf-8")
    print(f"PASS: версия {version} записана в package.json, Cargo.toml, tauri.conf.json")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
