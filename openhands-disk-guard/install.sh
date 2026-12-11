#!/usr/bin/env bash
# Install OpenHands Disk Guard.
#
# The installer never deletes anything. It validates the configuration, then
# installs exactly one scheduler, in this order of preference:
#   1. systemd (system unit when running as root, otherwise a user unit);
#   2. cron, when the cron daemon is actually running;
#   3. a sandbox-only fallback daemon (setsid + nohup).
#
# It never installs a second scheduler while one is already configured.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PYTHON="${PYTHON:-python3}"
MODE="safe"
INTERVAL="900"
DRY_RUN="0"

usage() {
  cat <<'EOF'
Usage: install.sh [--mode monitor|safe|emergency] [--interval SECONDS] [--dry-run]
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --mode) MODE="${2:-safe}"; shift 2 ;;
    --interval) INTERVAL="${2:-900}"; shift 2 ;;
    --dry-run) DRY_RUN="1"; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage; exit 2 ;;
  esac
done

case "$MODE" in monitor|safe|emergency) ;; *) echo "invalid mode: $MODE" >&2; exit 2 ;; esac
case "$INTERVAL" in ''|*[!0-9]*) echo "interval must be a number" >&2; exit 2 ;; esac

MARKER="# openhands-disk-guard"
UNIT_NAME="openhands-disk-guard"
PYTHON_BIN="$(command -v "$PYTHON" || true)"
if [ -z "$PYTHON_BIN" ]; then
  echo "python3 is required" >&2
  exit 2
fi

echo "== OpenHands Disk Guard installer =="
echo "directory: $DIR"
echo "python:    $PYTHON_BIN"
echo "mode:      $MODE"
echo "interval:  ${INTERVAL}s"
echo "dry-run:   $DRY_RUN"

echo "-- validating configuration"
set +e
"$PYTHON_BIN" "$DIR/disk_guard.py" --mode monitor --json >/dev/null 2>"$DIR/logs/install-check.err"
status=$?
set -e
# monitor returns 1 when the disk is above the warning threshold, which is
# not an installation failure. A configuration error is exit code 2.
if [ "$status" -eq 2 ]; then
  cat "$DIR/logs/install-check.err" >&2
  rm -f "$DIR/logs/install-check.err"
  echo "configuration is invalid; refusing to install" >&2
  exit 2
fi
rm -f "$DIR/logs/install-check.err"

echo "-- checking for an existing scheduler"
EXISTING=""
if [ -f "/etc/systemd/system/${UNIT_NAME}.timer" ] || [ -f "$HOME/.config/systemd/user/${UNIT_NAME}.timer" ]; then
  EXISTING="systemd"
elif command -v crontab >/dev/null 2>&1 && crontab -l 2>/dev/null | grep -q "$MARKER"; then
  EXISTING="cron"
elif [ -f "$DIR/logs/daemon.pid" ] && kill -0 "$(cat "$DIR/logs/daemon.pid" 2>/dev/null)" 2>/dev/null; then
  EXISTING="daemon"
fi

if [ -n "$EXISTING" ]; then
  echo "an existing $EXISTING installation was found; not adding a second scheduler."
  echo "run uninstall.sh first to change the scheduler."
  exit 0
fi

install_systemd_unit() {
  local scope="$1" unit_dir="$2"
  echo "-- installing systemd $scope unit in $unit_dir"
  mkdir -p "$unit_dir"
  cat >"$unit_dir/${UNIT_NAME}.service" <<EOF
[Unit]
Description=OpenHands Disk Guard (${MODE})
After=local-fs.target

[Service]
Type=simple
ExecStart=${PYTHON_BIN} ${DIR}/disk_guard.py --mode ${MODE} --daemon --interval ${INTERVAL}
Restart=on-failure
RestartSec=30
Nice=10

[Install]
WantedBy=default.target
EOF
  cat >"$unit_dir/${UNIT_NAME}.timer" <<EOF
[Unit]
Description=Run OpenHands Disk Guard every 15 minutes

[Timer]
OnBootSec=2min
OnUnitActiveSec=15min
AccuracySec=1min
Persistent=true
Unit=${UNIT_NAME}.service

[Install]
WantedBy=timers.target
EOF
  if [ "$scope" = "system" ]; then
    systemctl daemon-reload
    systemctl enable --now "${UNIT_NAME}.timer"
    systemctl --no-pager --lines=0 status "${UNIT_NAME}.timer" || true
  else
    systemctl --user daemon-reload
    systemctl --user enable --now "${UNIT_NAME}.timer"
    systemctl --user --no-pager --lines=0 status "${UNIT_NAME}.timer" || true
    if command -v loginctl >/dev/null 2>&1; then
      loginctl enable-linger "$(id -un)" >/dev/null 2>&1 || true
    fi
  fi
  echo "INSTALLED: systemd ($scope)"
}

if [ "$DRY_RUN" = "1" ]; then
  if [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1; then
    if [ "$(id -u)" -eq 0 ]; then
      echo "dry-run: would install a system systemd unit and timer (every 15 min)"
    elif systemctl --user show-environment >/dev/null 2>&1; then
      echo "dry-run: would install a user systemd unit and timer (every 15 min)"
    else
      echo "dry-run: systemd is present but no user bus is available; would use the fallback daemon"
    fi
  elif command -v crontab >/dev/null 2>&1 && pgrep -x cron >/dev/null 2>&1; then
    echo "dry-run: would install a cron entry (every 15 min)"
  else
    echo "dry-run: would start a sandbox-only fallback daemon (not persistent across sandbox recreation)"
  fi
  exit 0
fi

if [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1; then
  if [ "$(id -u)" -eq 0 ]; then
    install_systemd_unit system /etc/systemd/system
    exit 0
  elif systemctl --user show-environment >/dev/null 2>&1; then
    install_systemd_unit user "$HOME/.config/systemd/user"
    exit 0
  fi
fi

if command -v crontab >/dev/null 2>&1 && pgrep -x cron >/dev/null 2>&1; then
  echo "-- installing cron entry"
  ( crontab -l 2>/dev/null | grep -v "$MARKER" || true
    echo "*/15 * * * * cd $DIR && $PYTHON_BIN $DIR/disk_guard.py --mode $MODE >> $DIR/logs/cron.log 2>&1 $MARKER"
  ) | crontab -
  echo "INSTALLED: cron"
  exit 0
fi

echo "-- no systemd or cron daemon available; starting the sandbox-only fallback"
mkdir -p "$DIR/logs"
if [ -f "$DIR/logs/daemon.pid" ]; then
  OLD_PID="$(cat "$DIR/logs/daemon.pid" 2>/dev/null || true)"
  if [ -n "$OLD_PID" ] && kill -0 "$OLD_PID" 2>/dev/null; then
    echo "daemon already running as pid $OLD_PID"
    exit 0
  fi
fi
setsid bash -c 'echo $$ >"$1/logs/daemon.pid"; exec "$2" "$1/disk_guard.py" --mode "$3" --daemon --interval "$4"' \
  _ "$DIR" "$PYTHON_BIN" "$MODE" "$INTERVAL" \
  >>"$DIR/logs/daemon.log" 2>&1 < /dev/null &
sleep 1
if kill -0 "$(cat "$DIR/logs/daemon.pid")" 2>/dev/null; then
  echo "INSTALLED — SANDBOX ONLY: pid $(cat "$DIR/logs/daemon.pid")"
  echo "This environment has neither systemd nor a running cron daemon. The daemon"
  echo "stops when the sandbox is recreated. For a persistent host, run this script"
  echo "on the host (systemd or cron) as described in README.md."
else
  echo "failed to start the fallback daemon; see $DIR/logs/daemon.log" >&2
  exit 1
fi
