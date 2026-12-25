#!/usr/bin/env bash
# Staging updater end-to-end test for Linux AppImage.
#
# This script never touches the production endpoint and never publishes a
# release. It requires a STAGING signing key owned by the project owner.
#
#   ./scripts/staging-update-test.sh --check   # validate prerequisites only
#   ./scripts/staging-update-test.sh --run     # full build + update test
#
# Environment:
#   STAGING_PRIVATE_KEY_PATH   path to the staging Tauri private key (required)
#   STAGING_PUBKEY             matching public key content (required)
#   STAGING_PRIVATE_KEY_PASSWORD  optional key password
#   STAGING_BASE_URL           default http://127.0.0.1:8787
#   STAGING_WORKDIR            default .staging-update
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORKDIR="${STAGING_WORKDIR:-$ROOT/.staging-update}"
BASE_URL="${STAGING_BASE_URL:-http://127.0.0.1:8787}"
MODE="${1:---check}"

fail() { echo "FAIL: $*" >&2; exit 1; }
note() { echo "INFO: $*"; }

check_prerequisites() {
  local missing=0
  for tool in node npm npx python3 curl; do
    if ! command -v "$tool" >/dev/null 2>&1; then
      echo "BLOCKED: нет $tool"
      missing=1
    fi
  done
  if ! command -v cargo >/dev/null 2>&1; then
    echo "BLOCKED: нет cargo/rust"
    missing=1
  fi
  if [ -z "${STAGING_PRIVATE_KEY_PATH:-}" ] || [ ! -f "${STAGING_PRIVATE_KEY_PATH:-}" ]; then
    echo "BLOCKED: STAGING_PRIVATE_KEY_PATH не задан или файл не найден"
    missing=1
  fi
  if [ -z "${STAGING_PUBKEY:-}" ]; then
    echo "BLOCKED: STAGING_PUBKEY не задан"
    missing=1
  fi
  case "$BASE_URL" in
    http://127.0.0.1:*|http://localhost:*) ;;
    *)
      echo "FAIL: staging endpoint должен быть локальным, получено $BASE_URL"
      exit 1
      ;;
  esac
  if [ "$missing" -ne 0 ]; then
    echo "BLOCKED: staging-тест не может быть запущен в этом окружении"
    exit 2
  fi
  echo "PASS: предварительные условия staging-теста выполнены"
}

copy_repo() {
  rm -rf "$WORKDIR"
  mkdir -p "$WORKDIR/src" "$WORKDIR/feed"
  (cd "$ROOT" && git archive HEAD) | tar -x -C "$WORKDIR/src"
}

build_version() {
  local version="$1"
  local work="$2"
  python3 "$work/scripts/set_version.py" "$version"
  (
    cd "$work"
    export TAURI_UPDATER_PUBKEY="$STAGING_PUBKEY"
    export TAURI_UPDATER_ENDPOINT="$BASE_URL/latest.json"
    python3 scripts/configure_updater.py --allow-insecure
    npm ci
    npm run build
    export TAURI_SIGNING_PRIVATE_KEY="$STAGING_PRIVATE_KEY_PATH"
    export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${STAGING_PRIVATE_KEY_PASSWORD:-}"
    npx tauri build --bundles appimage --config src-tauri/tauri.production.conf.json
  )
}

find_appimage() {
  local work="$1"
  local found
  found=$(find "$work/src-tauri/target/release/bundle/appimage" -maxdepth 1 -name '*.AppImage' | head -1)
  [ -n "$found" ] || fail "AppImage не найден в $work"
  echo "$found"
}

run_test() {
  check_prerequisites
  command -v xvfb-run >/dev/null 2>&1 || fail "нужен xvfb-run для headless-запуска"
  command -v xdotool >/dev/null 2>&1 || fail "нужен xdotool для подтверждения диалога обновления"

  copy_repo
  local v1="$WORKDIR/build-1.0.0"
  local v2="$WORKDIR/build-1.0.1"
  cp -a "$WORKDIR/src" "$v1"
  cp -a "$WORKDIR/src" "$v2"

  note "Сборка 1.0.0"
  build_version "1.0.0" "$v1"
  local app1
  app1=$(find_appimage "$v1")
  cp "$app1" "$WORKDIR/feed/ZatoPereveliStudio_1.0.0.AppImage"
  cp "$app1.sig" "$WORKDIR/feed/ZatoPereveliStudio_1.0.0.AppImage.sig"

  note "Сборка 1.0.1"
  build_version "1.0.1" "$v2"
  local app2
  app2=$(find_appimage "$v2")
  cp "$app2" "$WORKDIR/feed/ZatoPereveliStudio_1.0.1.AppImage"
  cp "$app2.sig" "$WORKDIR/feed/ZatoPereveliStudio_1.0.1.AppImage.sig"

  python3 "$ROOT/scripts/generate_latest_json.py" \
    --version 1.0.1 \
    --notes "Staging update test" \
    --base-url "$BASE_URL" \
    --artifact "linux-x86_64=$WORKDIR/feed/ZatoPereveliStudio_1.0.1.AppImage" \
    --allow-http \
    --output "$WORKDIR/feed/latest.json"

  python3 -m http.server 8787 --bind 127.0.0.1 --directory "$WORKDIR/feed" >"$WORKDIR/http.log" 2>&1 &
  local server_pid=$!
  trap 'kill "$server_pid" 2>/dev/null || true' EXIT
  sleep 1
  curl -fsS "$BASE_URL/latest.json" >/dev/null || fail "staging feed недоступен"

  local install_dir="$WORKDIR/installed"
  mkdir -p "$install_dir"
  cp "$WORKDIR/feed/ZatoPereveliStudio_1.0.0.AppImage" "$install_dir/ZatoPereveliStudio.AppImage"
  chmod +x "$install_dir/ZatoPereveliStudio.AppImage"

  local data_dir="${XDG_DATA_HOME:-$HOME/.local/share}/zato-pereveli-studio"
  mkdir -p "$data_dir"
  echo "sentinel" > "$data_dir/staging-sentinel.txt"

  note "Запуск 1.0.0 и ожидание обновления"
  ( xvfb-run -a "$install_dir/ZatoPereveliStudio.AppImage" >"$WORKDIR/app.log" 2>&1 & echo $! >"$WORKDIR/app.pid" )
  sleep 15
  xdotool key Return || true
  sleep 25

  grep -qi "1.0.1" "$WORKDIR/app.log" || fail "приложение не сообщило об обновлении 1.0.1"
  [ -f "$data_dir/staging-sentinel.txt" ] || fail "пользовательские данные потеряны"
  echo "PASS: staging-обновление обнаружено, установлено, данные сохранены"
}

case "$MODE" in
  --check) check_prerequisites ;;
  --run) run_test ;;
  *) fail "используйте --check или --run" ;;
esac
