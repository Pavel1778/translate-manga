#!/usr/bin/env python3
"""Build src-tauri/tauri.production.conf.json from the committed template.

The production public key and endpoint are supplied by the release owner through
environment variables. This script never generates or stores private keys.
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import re
import sys
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parent.parent
TEMPLATE = ROOT / "src-tauri" / "tauri.updater.template.json"
OUTPUT = ROOT / "src-tauri" / "tauri.production.conf.json"

PLACEHOLDER_PUBKEY = "__TAURI_UPDATER_PUBKEY__"
PLACEHOLDER_ENDPOINT = "__TAURI_UPDATER_ENDPOINT__"
LOCAL_HOSTS = {"localhost", "127.0.0.1", "0.0.0.0", "::1"}


def fail(message: str) -> None:
    print(f"FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def validate_pubkey(value: str) -> str:
    value = value.strip()
    if not value or value == PLACEHOLDER_PUBKEY:
        fail("TAURI_UPDATER_PUBKEY не задан")
    if len(value) < 64:
        fail("TAURI_UPDATER_PUBKEY слишком короткий для minisign-ключа")
    try:
        decoded = base64.b64decode(value, validate=True)
    except Exception as error:  # noqa: BLE001 - report the decoding failure
        fail(f"TAURI_UPDATER_PUBKEY не является base64: {error}")
    if b"minisign public key" not in decoded and not decoded.startswith(b"RW"):
        fail("TAURI_UPDATER_PUBKEY не похож на публичный ключ Tauri/minisign")
    return value


def validate_endpoint(value: str, allow_insecure: bool) -> str:
    value = value.strip()
    if not value or value == PLACEHOLDER_ENDPOINT:
        fail("TAURI_UPDATER_ENDPOINT не задан")
    parsed = urlparse(value)
    if parsed.scheme not in {"https", "http"}:
        fail("TAURI_UPDATER_ENDPOINT должен быть http(s)-URL")
    if not parsed.netloc:
        fail("TAURI_UPDATER_ENDPOINT должен содержать хост")
    if parsed.scheme == "http" and not allow_insecure:
        fail("HTTP разрешён только для staging (--allow-insecure)")
    host = (parsed.hostname or "").lower()
    if host in LOCAL_HOSTS or host.endswith(".local"):
        if not allow_insecure:
            fail(f"Локальный endpoint {host} разрешён только для staging (--allow-insecure)")
    return value


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--allow-insecure", action="store_true", help="разрешить http/localhost для staging")
    parser.add_argument("--dry-run", action="store_true", help="только проверить входные данные")
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()

    pubkey = validate_pubkey(os.environ.get("TAURI_UPDATER_PUBKEY", ""))
    endpoint = validate_endpoint(
        os.environ.get("TAURI_UPDATER_ENDPOINT", ""), args.allow_insecure
    )

    template = json.loads(TEMPLATE.read_text(encoding="utf-8"))
    updater = template.setdefault("plugins", {}).setdefault("updater", {})
    updater["pubkey"] = pubkey
    updater["endpoints"] = [endpoint]

    rendered = json.dumps(template, ensure_ascii=False, indent=2) + "\n"
    if re.search(r"__TAURI_UPDATER_[A-Z]+__", rendered):
        fail("в итоговой конфигурации остались placeholder-значения")
    if args.dry_run:
        print("PASS: production updater configuration is valid (dry run)")
        return 0

    args.output.write_text(rendered, encoding="utf-8")
    print(f"PASS: записана конфигурация {args.output.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
