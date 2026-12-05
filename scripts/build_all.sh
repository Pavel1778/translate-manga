#!/usr/bin/env bash
# Полная сборка Debian, AppImage и Windows установщиков.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
export PATH="$HOME/.cargo/bin:$PATH"

npm ci
npm run build

npx tauri build --bundles deb,appimage
python3 scripts/package_linux.py
python3 scripts/package_appimage.py

if [ "${SKIP_WINDOWS:-0}" != "1" ]; then
  rustup target add x86_64-pc-windows-msvc
  cargo install cargo-xwin --locked || true
  npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
  python3 scripts/package_windows.py
fi

VERSION="$(python3 -c 'import json;print(json.load(open("package.json"))["version"])')"
OUT="releases/${VERSION}"
sha256sum "$OUT"/*.deb "$OUT"/*.exe "$OUT"/*.AppImage > "$OUT"/SHA256SUMS.txt
python3 scripts/verify_release.py --releases-dir "$OUT"
ls -lh "$OUT"
