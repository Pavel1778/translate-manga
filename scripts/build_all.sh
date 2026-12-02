#!/usr/bin/env bash
# Полная сборка Debian и Windows установщиков.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
export PATH="$HOME/.cargo/bin:$PATH"

npm install
npm run build

npx tauri build --bundles deb
python3 scripts/package_linux.py

rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked || true
npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
python3 scripts/package_windows.py

sha256sum releases/*.deb releases/*.exe > releases/SHA256SUMS.txt
ls -lh releases
