#!/usr/bin/env python3
"""Create a Tauri v2 latest.json from signed updater artifacts.

Each --artifact value is PLATFORM=PATH, where PATH is the updater bundle
(AppImage on Linux, NSIS installer on Windows). The matching signature must be
stored next to it as PATH.sig.
"""
from __future__ import annotations

import argparse
import base64
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote, urlparse

ALLOWED_PLATFORMS = {
    "linux-x86_64",
    "linux-aarch64",
    "windows-x86_64",
    "windows-i686",
    "windows-aarch64",
    "darwin-x86_64",
    "darwin-aarch64",
}
SEMVER = re.compile(r"^v?\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$")


def fail(message: str) -> None:
    print(f"FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def read_signature(path: Path) -> str:
    if not path.is_file():
        fail(f"нет файла подписи {path}")
    signature = path.read_text(encoding="utf-8").strip()
    if not signature:
        fail(f"пустая подпись {path}")
    try:
        base64.b64decode(signature, validate=True)
    except Exception as error:  # noqa: BLE001
        fail(f"подпись {path} не является base64: {error}")
    return signature


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--notes", default="")
    parser.add_argument("--pub-date", default=None)
    parser.add_argument("--base-url", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--artifact", action="append", default=[], metavar="PLATFORM=PATH")
    parser.add_argument("--allow-http", action="store_true")
    args = parser.parse_args()

    if not SEMVER.match(args.version):
        fail(f"версия не является SemVer: {args.version}")

    parsed_base = urlparse(args.base_url)
    if parsed_base.scheme not in {"https", "http"}:
        fail("--base-url должен быть http(s)-URL")
    if parsed_base.scheme == "http" and not args.allow_http:
        fail("HTTP разрешён только для staging (--allow-http)")

    platforms: dict[str, dict[str, str]] = {}
    for entry in args.artifact:
        if "=" not in entry:
            fail(f"ожидался PLATFORM=PATH, получено: {entry}")
        platform, raw_path = entry.split("=", 1)
        platform = platform.strip()
        if platform not in ALLOWED_PLATFORMS:
            fail(f"неизвестная платформа {platform}")
        if platform in platforms:
            fail(f"платформа {platform} указана дважды")
        artifact = Path(raw_path).resolve()
        if not artifact.is_file():
            fail(f"нет артефакта {artifact}")
        signature = read_signature(Path(f"{artifact}.sig"))
        url = args.base_url.rstrip("/") + "/" + quote(artifact.name)
        platforms[platform] = {"signature": signature, "url": url}

    if not platforms:
        fail("не передан ни один --artifact")

    pub_date = args.pub_date or datetime.now(timezone.utc).replace(microsecond=0).isoformat()
    manifest = {
        "version": args.version.lstrip("v"),
        "notes": args.notes,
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
