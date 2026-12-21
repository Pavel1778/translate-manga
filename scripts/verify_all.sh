#!/usr/bin/env bash
# One-command self-verification for the whole project.
#
#   bash scripts/verify_all.sh            # full: TypeScript, vitest, build,
#                                         # cargo test (incl. headless selftest),
#                                         # clippy, fmt, GUI smoke
#   bash scripts/verify_all.sh --no-gui   # skip the Xvfb GUI smoke
#   bash scripts/verify_all.sh --fast     # skip build + GUI (tests only)
#
# Installs the Linux build dependencies if pkg-config/glib are missing, because
# this sandbox resets apt packages between sessions.
set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1
DO_GUI=1
DO_BUILD=1
for arg in "$@"; do
  case "$arg" in
    --no-gui) DO_GUI=0 ;;
    --fast) DO_GUI=0; DO_BUILD=0 ;;
  esac
done

FAIL=0
step() {
  local name="$1"; shift
  echo ""
  echo "===== $name ====="
  if "$@"; then
    echo "PASS: $name"
  else
    echo "FAIL: $name"
    FAIL=1
  fi
}

ensure_build_deps() {
  if pkg-config --exists glib-2.0 2>/dev/null; then return 0; fi
  echo "Installing Linux build dependencies (pkg-config/glib/gtk/webkit)…"
  sudo apt-get update -qq >/dev/null 2>&1 || true
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
    pkg-config libglib2.0-dev libgtk-3-dev libwebkit2gtk-4.1-dev \
    libayatana-appindicator3-dev librsvg2-dev libssl-dev cmake clang libclang-dev \
    xvfb openbox xdotool imagemagick dbus-x11 >/dev/null 2>&1
  pkg-config --exists glib-2.0 2>/dev/null
}

step "build dependencies" ensure_build_deps

ensure_gui_deps() {
  if command -v Xvfb >/dev/null && command -v xdotool >/dev/null && command -v import >/dev/null; then
    return 0
  fi
  echo "Installing GUI tooling (xvfb/openbox/xdotool/imagemagick/dbus-x11)…"
  sudo apt-get update -qq >/dev/null 2>&1 || true
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
    xvfb openbox xdotool imagemagick dbus-x11 >/dev/null 2>&1
  command -v Xvfb >/dev/null && command -v xdotool >/dev/null && command -v import >/dev/null
}

export PATH="/workspace/.toolchain/cargo/bin:$PATH"
export RUSTUP_HOME=/workspace/.toolchain/rustup
export CARGO_HOME=/workspace/.toolchain/cargo
export CARGO_TARGET_DIR=/tmp/target

if [ ! -d node_modules ]; then
  step "npm ci" npm ci
fi

step "tsc --noEmit" npx tsc --noEmit
step "vitest run" npx vitest run
if [ "$DO_BUILD" = "1" ]; then
  step "npm run build" npm run build
fi

cargo_step() {
  ( cd src-tauri && cargo "$@" )
}
step "cargo test (locked)" cargo_step test --locked
step "cargo clippy (all targets)" cargo_step clippy --all-targets --locked
step "cargo fmt --check" cargo_step fmt --check

if [ "$DO_GUI" = "1" ]; then
  step "GUI tooling" ensure_gui_deps
  step "cargo build --release (for GUI smoke)" cargo_step build --locked --release
  export ZPS_BIN="/tmp/target/release/zato-pereveli-studio"
  echo ""
  echo "===== GUI smoke ====="
  bash scripts/gui_smoke.sh
  gui_status=$?
  if [ "$gui_status" = "1" ]; then FAIL=1; fi
  if [ "$gui_status" = "2" ]; then echo "SKIP: GUI smoke (tooling unavailable)"; fi
fi

echo ""
if [ "$FAIL" = "0" ]; then
  echo "RESULT: ALL CHECKS PASSED"
else
  echo "RESULT: FAILURES ABOVE"
fi
exit "$FAIL"
