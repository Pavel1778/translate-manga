#!/usr/bin/env python3
"""Merge per-platform latest.json fragments produced by build jobs."""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def fail(message: str) -> None:
    print(f"FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("fragments", nargs="+", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    versions: set[str] = set()
    notes = ""
    pub_date = ""
    platforms: dict[str, dict[str, str]] = {}

    for fragment in args.fragments:
        data = json.loads(fragment.read_text(encoding="utf-8"))
        version = str(data.get("version", "")).lstrip("v")
        if not version:
            fail(f"во фрагменте {fragment} нет version")
        versions.add(version)
        notes = notes or str(data.get("notes", ""))
        pub_date = pub_date or str(data.get("pub_date", ""))
        for platform, entry in (data.get("platforms") or {}).items():
            if platform in platforms:
                fail(f"платформа {platform} встречается в нескольких фрагментах")
            if not entry.get("url") or not entry.get("signature"):
                fail(f"неполная запись платформы {platform}")
            platforms[platform] = entry

    if len(versions) != 1:
        fail(f"фрагменты содержат разные версии: {sorted(versions)}")
    if not platforms:
        fail("не найдено ни одной платформы")

    manifest = {
        "version": versions.pop(),
        "notes": notes,
        "pub_date": pub_date,
        "platforms": platforms,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"PASS: {args.output} ({len(platforms)} платформ)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
