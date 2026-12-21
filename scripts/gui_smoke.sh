#!/usr/bin/env bash
# Headless GUI smoke check for the Tauri app.
#
# Launches the real release binary under Xvfb with several documents (multi-path
# startup), switches tabs, takes a screenshot, then fails if the frontend error
# log recorded a tile/canvas failure (RENDER-TILE-01 class). The app writes such
# errors to <ZPS_DATA_DIR>/gui-errors.log via the `append_gui_log` command.
#
# Exit codes: 0 PASS, 1 FAIL, 2 SKIP (missing GUI tooling / binary).
set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FIXTURES="$ROOT/src-tauri/tests/fixtures/ocr"

if ! command -v Xvfb >/dev/null || ! command -v xdotool >/dev/null || ! command -v import >/dev/null; then
  echo "GUI SMOKE: SKIP (need Xvfb, xdotool, imagemagick 'import')"
  exit 2
fi

BIN=""
if [ -z "$BIN" ]; then
  for candidate in \
    "$ROOT/src-tauri/target/release/zato-pereveli-studio" \
    "/tmp/target/release/zato-pereveli-studio"; do
    if [ -x "$candidate" ]; then BIN="$candidate"; break; fi
  done
fi
if [ -z "$BIN" ] || [ ! -x "$BIN" ]; then
  echo "GUI SMOKE: SKIP (no release binary; run 'cargo build --release')"
  exit 2
fi

WORK="$(mktemp -d /tmp/zps-gui-smoke.XXXXXX)"
DATA="$WORK/data"; HOME_DIR="$WORK/home"
mkdir -p "$DATA" "$HOME_DIR/.local/share"
for name in a b c; do
  mkdir -p "$WORK/$name"
  cp "$FIXTURES/japanese.png" "$WORK/$name/page_001.png"
  cp "$FIXTURES/english.png" "$WORK/$name/page_002.png"
done

DISPLAY_NUM=":97"
if ! (DISPLAY=$DISPLAY_NUM xdpyinfo >/dev/null 2>&1); then
  setsid Xvfb "$DISPLAY_NUM" -screen 0 1600x1000x24 >"$WORK/xvfb.log" 2>&1 </dev/null &
  XVFB_PID=$!
  sleep 2
else
  XVFB_PID=""
fi
( setsid env DISPLAY=$DISPLAY_NUM openbox >"$WORK/openbox.log" 2>&1 </dev/null & ) || true

launcher="$WORK/launch.sh"
cat >"$launcher" <<EOF
#!/bin/bash
export HOME="$HOME_DIR"
export ZPS_DATA_DIR="$DATA"
export XDG_DATA_HOME="$HOME_DIR/.local/share"
export XDG_RUNTIME_DIR="$WORK/runtime"
mkdir -p "\$XDG_RUNTIME_DIR"; chmod 700 "\$XDG_RUNTIME_DIR"
exec "$BIN" "$WORK/a" "$WORK/b" "$WORK/c"
EOF
chmod +x "$launcher"

setsid env DISPLAY=$DISPLAY_NUM dbus-run-session -- "$launcher" >"$WORK/app.log" 2>&1 </dev/null &
APP_WRAPPER=$!

ok=0
for _ in $(seq 1 40); do
  if DISPLAY=$DISPLAY_NUM xdotool search --name "Редактор" >/dev/null 2>&1; then ok=1; break; fi
  sleep 0.5
done
if [ "$ok" != "1" ]; then
  echo "GUI SMOKE: FAIL — window did not appear"
  kill "$APP_WRAPPER" 2>/dev/null || true
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
  rm -rf "$WORK"
  exit 1
fi

# Cycle tabs a few times (first three tab positions in a 3-document strip).
for x in 150 300 450 150 450; do
  DISPLAY=$DISPLAY_NUM xdotool mousemove "$x" 75 click 1 >/dev/null 2>&1 || true
  sleep 0.4
done
sleep 1
DISPLAY=$DISPLAY_NUM import -window root "$WORK/screenshot.png" >/dev/null 2>&1 || true

kill -9 -"$APP_WRAPPER" 2>/dev/null || true
pkill -9 -f "$(basename "$BIN")" 2>/dev/null || true
sleep 0.5

status=0
log="$DATA/gui-errors.log"
if [ -f "$log" ]; then
  echo "GUI SMOKE: frontend error log:"
  sed 's/^/  /' "$log" | head -20
  if grep -qiE "IndexSizeError|sh value is not equal|Некорректный тайл" "$log"; then
    echo "GUI SMOKE: FAIL — tile/canvas error recorded"
    status=1
  fi
else
  echo "GUI SMOKE: no frontend errors recorded"
fi

if [ -f "$WORK/screenshot.png" ]; then
  size=$(wc -c <"$WORK/screenshot.png")
  echo "GUI SMOKE: screenshot ${size} bytes"
  if [ "$size" -lt 5000 ]; then
    echo "GUI SMOKE: FAIL — screenshot looks blank"
    status=1
  fi
fi

[ -n "$XVFB_PID" ] && kill -9 -"$XVFB_PID" 2>/dev/null || true
[ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
pkill -9 -f "$(basename "$BIN")" 2>/dev/null || true
rm -rf "$WORK"

if [ "$status" = "0" ]; then
  echo "GUI SMOKE: PASS"
else
  echo "GUI SMOKE: FAIL"
fi
exit "$status"
