#!/usr/bin/env bash
# Stop and remove OpenHands Disk Guard schedulers. Logs are kept.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
UNIT_NAME="openhands-disk-guard"
MARKER="# openhands-disk-guard"
REMOVED=""

if [ -f "/etc/systemd/system/${UNIT_NAME}.timer" ] && [ "$(id -u)" -eq 0 ]; then
  echo "-- removing system systemd unit"
  systemctl disable --now "${UNIT_NAME}.timer" >/dev/null 2>&1 || true
  rm -f "/etc/systemd/system/${UNIT_NAME}.timer" "/etc/systemd/system/${UNIT_NAME}.service"
  systemctl daemon-reload >/dev/null 2>&1 || true
  REMOVED="systemd (system)"
fi

if [ -f "$HOME/.config/systemd/user/${UNIT_NAME}.timer" ]; then
  echo "-- removing user systemd unit"
  systemctl --user disable --now "${UNIT_NAME}.timer" >/dev/null 2>&1 || true
  rm -f "$HOME/.config/systemd/user/${UNIT_NAME}.timer" "$HOME/.config/systemd/user/${UNIT_NAME}.service"
  systemctl --user daemon-reload >/dev/null 2>&1 || true
  REMOVED="${REMOVED:+$REMOVED, }systemd (user)"
fi

if command -v crontab >/dev/null 2>&1 && crontab -l 2>/dev/null | grep -q "$MARKER"; then
  echo "-- removing cron entry"
  crontab -l 2>/dev/null | grep -v "$MARKER" | crontab - || true
  REMOVED="${REMOVED:+$REMOVED, }cron"
fi

if [ -f "$DIR/logs/daemon.pid" ]; then
  PID="$(cat "$DIR/logs/daemon.pid" 2>/dev/null || true)"
  if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
    CMDLINE="$(tr '\0' ' ' <"/proc/$PID/cmdline" 2>/dev/null || true)"
    case "$CMDLINE" in
      *disk_guard.py*)
        echo "-- stopping fallback daemon pid $PID"
        kill -TERM "$PID" 2>/dev/null || true
        for _ in $(seq 1 20); do
          kill -0 "$PID" 2>/dev/null || break
          sleep 0.5
        done
        kill -0 "$PID" 2>/dev/null && kill -KILL "$PID" 2>/dev/null || true
        REMOVED="${REMOVED:+$REMOVED, }sandbox daemon"
        ;;
      *)
        echo "pid $PID is not disk_guard.py; not killing it" >&2
        ;;
    esac
  fi
  rm -f "$DIR/logs/daemon.pid"
fi

if [ -z "$REMOVED" ]; then
  echo "nothing installed"
else
  echo "UNINSTALLED: $REMOVED"
  echo "logs are kept in $DIR/logs"
fi
