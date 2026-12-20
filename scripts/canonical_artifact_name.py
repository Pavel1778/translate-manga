#!/usr/bin/env python3
"""Canonical release asset name: lowercase stem, spaces to hyphens, keep ext.

Tauri names bundles after productName ("Zato Pereveli Studio_1.5.2_amd64.AppImage").
Spaces break `xargs sha256sum`; lowercasing the whole name turns `.AppImage` into
`.appimage` and the upload globs miss it. This helper is used by release.yml.
"""
import sys


def canonical_name(name: str) -> str:
    stem, dot, extension = name.rpartition(".")
    if not dot:
        return name.lower()
    stem = "-".join(stem.lower().split())
    return f"{stem}.{extension}"


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: canonical_artifact_name.py <file-name>", file=sys.stderr)
        raise SystemExit(2)
    print(canonical_name(sys.argv[1]))
